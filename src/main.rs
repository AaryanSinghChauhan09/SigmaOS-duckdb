//! sigmaos-duckdb CLI — build and cost a query plan over a registered schema.
//!
//! Usage:
//!   sigmaos-duckdb plan --table T --schema "col:type[,col:type...]" [--rows N]
//!       [--select a,b | --select '*']
//!       [--where "col op value"]...   op: = != > < >= <=
//!       [--group a,b] [--order col:asc|desc]... [--limit N]
//!
//! Prints generated SQL and the planner's row estimate.

use sigmaos_duckdb::{
    AnalyticsSession, ColumnDef, ColumnType, DuckDbConfig, FilterOp, LiteralValue, QueryPlan,
    SortOrder, TableSchema,
};
use std::process::ExitCode;

fn parse_col_type(s: &str) -> Option<ColumnType> {
    Some(match s.to_ascii_lowercase().as_str() {
        "int" | "int64" | "integer" | "bigint" => ColumnType::Int64,
        "float" | "float64" | "double" | "real" => ColumnType::Float64,
        "varchar" | "text" | "string" | "str" => ColumnType::Varchar,
        "bool" | "boolean" => ColumnType::Boolean,
        "timestamp" | "ts" | "datetime" => ColumnType::Timestamp,
        _ => return None,
    })
}

fn parse_schema(spec: &str) -> Result<Vec<ColumnDef>, String> {
    let mut cols = Vec::new();
    for part in spec.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        // col:type or col:type:null
        let (name, rest) = part.split_once(':').unwrap_or((part, "varchar"));
        let (ty, nullable) = match rest.split_once(':') {
            Some((t, n)) => (
                t,
                n.eq_ignore_ascii_case("null") || n.eq_ignore_ascii_case("true"),
            ),
            None => (rest, false),
        };
        let col_type = parse_col_type(ty).ok_or_else(|| format!("unknown type: {ty}"))?;
        if name.trim().is_empty() {
            return Err("empty column name".into());
        }
        cols.push(ColumnDef {
            name: name.trim().to_string(),
            col_type,
            nullable,
        });
    }
    if cols.is_empty() {
        return Err("schema has no columns".into());
    }
    Ok(cols)
}

fn parse_literal(s: &str) -> LiteralValue {
    match s.to_ascii_lowercase().as_str() {
        "true" => return LiteralValue::Bool(true),
        "false" => return LiteralValue::Bool(false),
        _ => {}
    }
    if let Ok(i) = s.parse::<i64>() {
        return LiteralValue::Int(i);
    }
    if let Ok(f) = s.parse::<f64>() {
        return LiteralValue::Float(f);
    }
    LiteralValue::Text(s.to_string())
}

fn parse_where(s: &str) -> Result<(String, FilterOp, LiteralValue), String> {
    for (sym, op) in [
        ("!=", FilterOp::Neq),
        (">=", FilterOp::Gte),
        ("<=", FilterOp::Lte),
        ("=", FilterOp::Eq),
        (">", FilterOp::Gt),
        ("<", FilterOp::Lt),
    ] {
        if let Some((col, val)) = s.split_once(sym) {
            let col = col.trim();
            let val = val.trim();
            if col.is_empty() || val.is_empty() {
                break;
            }
            return Ok((col.to_string(), op, parse_literal(val)));
        }
    }
    Err(format!("bad --where spec: {s} (want 'col op value')"))
}

fn usage() -> ! {
    eprintln!("usage: sigmaos-duckdb plan --table T --schema 'col:type,...' [--rows N] [--select ...] [--where ...] [--group ...] [--order ...] [--limit N]");
    std::process::exit(2);
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) != Some("plan") {
        usage();
    }
    let rest = &args[1..];
    let opt = |name: &str| -> Option<String> {
        rest.iter()
            .position(|a| a == name)
            .and_then(|i| rest.get(i + 1))
            .cloned()
    };
    let all = |name: &str| -> Vec<String> {
        rest.iter()
            .enumerate()
            .filter(|(_, a)| a.as_str() == name)
            .filter_map(|(i, _)| rest.get(i + 1).cloned())
            .collect()
    };

    let (Some(table), Some(schema)) = (opt("--table"), opt("--schema")) else {
        usage();
    };
    let rows: u64 = opt("--rows").and_then(|s| s.parse().ok()).unwrap_or(1000);
    let cols = match parse_schema(&schema) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("sigmaos-duckdb: schema: {e}");
            return ExitCode::FAILURE;
        }
    };

    let mut session = AnalyticsSession::new(DuckDbConfig::default());
    if let Err(e) = session.register_table(TableSchema {
        name: table.clone(),
        columns: cols,
        estimated_rows: rows,
    }) {
        eprintln!("sigmaos-duckdb: {e}");
        return ExitCode::FAILURE;
    }

    let mut plan = QueryPlan::from_table(&table);
    // projections
    let selects = all("--select");
    if !selects.is_empty() {
        let cols: Vec<String> = selects
            .iter()
            .flat_map(|s| s.split(',').map(|c| c.trim().to_string()))
            .filter(|c| !c.is_empty())
            .collect();
        plan = plan.select(cols);
    } else {
        plan = plan.select(["*"]);
    }
    for w in all("--where") {
        match parse_where(&w) {
            Ok((col, op, val)) => plan = plan.filter(col, op, val),
            Err(e) => {
                eprintln!("sigmaos-duckdb: {e}");
                return ExitCode::FAILURE;
            }
        }
    }
    if let Some(g) = opt("--group") {
        plan = plan.group_by(
            g.split(',')
                .map(|c| c.trim().to_string())
                .collect::<Vec<_>>(),
        );
    }
    for o in all("--order") {
        let (col, ord) = o.rsplit_once(':').unwrap_or((o.as_str(), "asc"));
        plan = plan.order_by(
            col.trim(),
            if ord.eq_ignore_ascii_case("desc") {
                SortOrder::Desc
            } else {
                SortOrder::Asc
            },
        );
    }
    if let Some(l) = opt("--limit").and_then(|s| s.parse().ok()) {
        plan = plan.limit(l);
    }

    match (plan.to_sql(), session.validate_and_estimate(&plan)) {
        (Ok(sql), Ok(cost)) => {
            println!("{sql}");
            println!(
                "-- est_rows={} sort={} agg={}",
                cost.estimated_output_rows, cost.requires_sort, cost.requires_aggregation
            );
            ExitCode::SUCCESS
        }
        (Err(e), _) | (_, Err(e)) => {
            eprintln!("sigmaos-duckdb: {e}");
            ExitCode::FAILURE
        }
    }
}
