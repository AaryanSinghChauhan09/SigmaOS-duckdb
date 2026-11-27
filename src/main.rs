use sigmaos_duckdb::{
    AnalyticsSession, ColumnDef, ColumnType, DuckDbConfig, FilterOp, LiteralValue, QueryPlan,
    SortOrder, TableSchema,
};
use std::env;
use std::process;

fn main() {
    let args: Vec<String> = env::args().collect();
    let cmd = args.get(1).map(String::as_str).unwrap_or("help");

    match cmd {
        "sample-plan" => {
            let mut session = AnalyticsSession::new(DuckDbConfig::default());
            session
                .register_table(TableSchema {
                    name: "telemetry".to_string(),
                    columns: vec![
                        ColumnDef {
                            name: "host".to_string(),
                            col_type: ColumnType::Varchar,
                            nullable: false,
                        },
                        ColumnDef {
                            name: "cpu_pct".to_string(),
                            col_type: ColumnType::Float64,
                            nullable: false,
                        },
                    ],
                    estimated_rows: 10_000,
                })
                .unwrap_or_else(|e| {
                    eprintln!("Error: {}", e);
                    process::exit(1);
                });

            let plan = QueryPlan::from_table("telemetry")
                .select(["host", "cpu_pct"])
                .filter("cpu_pct", FilterOp::Gt, LiteralValue::Float(80.0))
                .order_by("cpu_pct", SortOrder::Desc)
                .limit(20);

            match (plan.to_sql(), session.validate_and_estimate(&plan)) {
                (Ok(sql), Ok(cost)) => {
                    println!("SQL: {}", sql);
                    println!("Estimated rows: {}", cost.estimated_output_rows);
                }
                (Err(e), _) | (_, Err(e)) => {
                    eprintln!("Error: {}", e);
                    process::exit(1);
                }
            }
        }
        _ => {
            println!("sigmaos-duckdb - DuckDB Query Planner & Analytics Wrapper");
            println!("Usage: sigmaos-duckdb sample-plan");
        }
    }
}
