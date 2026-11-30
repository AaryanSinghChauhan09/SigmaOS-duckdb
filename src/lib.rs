#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use thiserror::Error;

/// Errors returned by the DuckDB integration layer.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum DuckDbError {
    #[error("invalid SQL identifier '{0}'")]
    InvalidIdentifier(String),

    #[error("table '{0}' is not registered")]
    UnknownTable(String),

    #[error("column '{column}' does not exist in table '{table}'")]
    UnknownColumn { table: String, column: String },

    #[error("query plan must specify at least one projection or '*'")]
    EmptyProjection,

    #[error("serialization error: {0}")]
    Serialization(String),
}

/// Supported DuckDB column data types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColumnType {
    Int64,
    Float64,
    Varchar,
    Boolean,
    Timestamp,
}

/// Table column definition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColumnDef {
    pub name: String,
    pub col_type: ColumnType,
    pub nullable: bool,
}

/// Registered table schema with estimated row count for planning.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableSchema {
    pub name: String,
    pub columns: Vec<ColumnDef>,
    pub estimated_rows: u64,
}

/// Comparison operators for query filters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FilterOp {
    Eq,
    Neq,
    Gt,
    Lt,
    Gte,
    Lte,
}

impl FilterOp {
    fn as_sql(self) -> &'static str {
        match self {
            Self::Eq => "=",
            Self::Neq => "!=",
            Self::Gt => ">",
            Self::Lt => "<",
            Self::Gte => ">=",
            Self::Lte => "<=",
        }
    }
}

/// Typed literal value for filter predicates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum LiteralValue {
    Int(i64),
    Float(f64),
    Text(String),
    Bool(bool),
}

impl LiteralValue {
    fn to_sql(&self) -> String {
        match self {
            Self::Int(v) => v.to_string(),
            Self::Float(v) => format!("{}", v),
            Self::Text(s) => format!("'{}'", s.replace('\'', "''")),
            Self::Bool(b) => {
                if *b {
                    "TRUE".to_string()
                } else {
                    "FALSE".to_string()
                }
            }
        }
    }
}

/// Filter predicate in a query plan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FilterPredicate {
    pub column: String,
    pub op: FilterOp,
    pub value: LiteralValue,
}

/// Sort direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SortOrder {
    Asc,
    Desc,
}

/// Sort specification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrderByClause {
    pub column: String,
    pub order: SortOrder,
}

/// Estimated execution cost for a query plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanCost {
    pub estimated_output_rows: u64,
    pub requires_sort: bool,
    pub requires_aggregation: bool,
}

/// Embedded DuckDB engine configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DuckDbConfig {
    pub database_path: Option<String>,
    pub memory_limit_mb: u64,
    pub threads: u32,
    pub read_only: bool,
}

impl Default for DuckDbConfig {
    fn default() -> Self {
        Self {
            database_path: None,
            memory_limit_mb: 1024,
            threads: 4,
            read_only: false,
        }
    }
}

/// Logical query plan wrapper for DuckDB.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QueryPlan {
    pub source_table: String,
    pub projections: Vec<String>,
    pub filters: Vec<FilterPredicate>,
    pub group_by: Vec<String>,
    pub order_by: Vec<OrderByClause>,
    pub limit: Option<u64>,
}

fn validate_identifier(ident: &str) -> Result<(), DuckDbError> {
    if ident.is_empty() {
        return Err(DuckDbError::InvalidIdentifier(ident.to_string()));
    }
    let mut chars = ident.chars();
    let first = chars.next().unwrap();
    if !(first.is_ascii_alphabetic() || first == '_') {
        return Err(DuckDbError::InvalidIdentifier(ident.to_string()));
    }
    if !chars.all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(DuckDbError::InvalidIdentifier(ident.to_string()));
    }
    Ok(())
}

impl QueryPlan {
    /// Creates a new query plan targeting `source_table`.
    pub fn from_table(source_table: impl Into<String>) -> Self {
        Self {
            source_table: source_table.into(),
            projections: Vec::new(),
            filters: Vec::new(),
            group_by: Vec::new(),
            order_by: Vec::new(),
            limit: None,
        }
    }

    pub fn select(mut self, columns: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.projections = columns.into_iter().map(Into::into).collect();
        self
    }

    pub fn filter(mut self, column: impl Into<String>, op: FilterOp, value: LiteralValue) -> Self {
        self.filters.push(FilterPredicate {
            column: column.into(),
            op,
            value,
        });
        self
    }

    pub fn group_by(mut self, columns: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.group_by = columns.into_iter().map(Into::into).collect();
        self
    }

    pub fn order_by(mut self, column: impl Into<String>, order: SortOrder) -> Self {
        self.order_by.push(OrderByClause {
            column: column.into(),
            order,
        });
        self
    }

    pub fn limit(mut self, limit: u64) -> Self {
        self.limit = Some(limit);
        self
    }

    /// Renders a DuckDB-compatible SQL query after validating all identifiers.
    pub fn to_sql(&self) -> Result<String, DuckDbError> {
        validate_identifier(&self.source_table)?;
        if self.projections.is_empty() {
            return Err(DuckDbError::EmptyProjection);
        }

        for proj in &self.projections {
            if proj != "*" {
                validate_identifier(proj)?;
            }
        }
        for f in &self.filters {
            validate_identifier(&f.column)?;
        }
        for g in &self.group_by {
            validate_identifier(g)?;
        }
        for o in &self.order_by {
            validate_identifier(&o.column)?;
        }

        let mut sql = format!(
            "SELECT {} FROM {}",
            self.projections.join(", "),
            self.source_table
        );

        if !self.filters.is_empty() {
            let clauses: Vec<String> = self
                .filters
                .iter()
                .map(|f| format!("{} {} {}", f.column, f.op.as_sql(), f.value.to_sql()))
                .collect();
            sql.push_str(" WHERE ");
            sql.push_str(&clauses.join(" AND "));
        }

        if !self.group_by.is_empty() {
            sql.push_str(" GROUP BY ");
            sql.push_str(&self.group_by.join(", "));
        }

        if !self.order_by.is_empty() {
            let orders: Vec<String> = self
                .order_by
                .iter()
                .map(|o| {
                    let dir = match o.order {
                        SortOrder::Asc => "ASC",
                        SortOrder::Desc => "DESC",
                    };
                    format!("{} {}", o.column, dir)
                })
                .collect();
            sql.push_str(" ORDER BY ");
            sql.push_str(&orders.join(", "));
        }

        if let Some(limit) = self.limit {
            sql.push_str(&format!(" LIMIT {}", limit));
        }

        Ok(sql)
    }
}

/// Embedded analytics session holding registered schemas.
#[derive(Debug, Default)]
pub struct AnalyticsSession {
    pub config: DuckDbConfig,
    tables: HashMap<String, TableSchema>,
}

impl AnalyticsSession {
    pub fn new(config: DuckDbConfig) -> Self {
        Self {
            config,
            tables: HashMap::new(),
        }
    }

    /// Registers a table schema after validating its identifiers.
    pub fn register_table(&mut self, schema: TableSchema) -> Result<(), DuckDbError> {
        validate_identifier(&schema.name)?;
        for col in &schema.columns {
            validate_identifier(&col.name)?;
        }
        self.tables.insert(schema.name.clone(), schema);
        Ok(())
    }

    /// Validates a query plan against the registered schemas and returns a cost estimate.
    pub fn validate_and_estimate(&self, plan: &QueryPlan) -> Result<PlanCost, DuckDbError> {
        let schema = self
            .tables
            .get(&plan.source_table)
            .ok_or_else(|| DuckDbError::UnknownTable(plan.source_table.clone()))?;

        if plan.projections.is_empty() {
            return Err(DuckDbError::EmptyProjection);
        }

        let has_col = |name: &str| schema.columns.iter().any(|c| c.name == name);

        for proj in &plan.projections {
            if proj != "*" && !has_col(proj) {
                return Err(DuckDbError::UnknownColumn {
                    table: schema.name.clone(),
                    column: proj.clone(),
                });
            }
        }

        for f in &plan.filters {
            if !has_col(&f.column) {
                return Err(DuckDbError::UnknownColumn {
                    table: schema.name.clone(),
                    column: f.column.clone(),
                });
            }
        }

        for g in &plan.group_by {
            if !has_col(g) {
                return Err(DuckDbError::UnknownColumn {
                    table: schema.name.clone(),
                    column: g.clone(),
                });
            }
        }

        for o in &plan.order_by {
            if !has_col(&o.column) {
                return Err(DuckDbError::UnknownColumn {
                    table: schema.name.clone(),
                    column: o.column.clone(),
                });
            }
        }

        let mut est = schema.estimated_rows;
        if !plan.filters.is_empty() {
            est = (est / 2).max(1);
        }
        if let Some(lim) = plan.limit {
            est = est.min(lim);
        }

        Ok(PlanCost {
            estimated_output_rows: est,
            requires_sort: !plan.order_by.is_empty(),
            requires_aggregation: !plan.group_by.is_empty(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_session() -> AnalyticsSession {
        let mut session = AnalyticsSession::new(DuckDbConfig::default());
        session
            .register_table(TableSchema {
                name: "events".to_string(),
                columns: vec![
                    ColumnDef {
                        name: "id".to_string(),
                        col_type: ColumnType::Int64,
                        nullable: false,
                    },
                    ColumnDef {
                        name: "region".to_string(),
                        col_type: ColumnType::Varchar,
                        nullable: false,
                    },
                    ColumnDef {
                        name: "latency_ms".to_string(),
                        col_type: ColumnType::Float64,
                        nullable: true,
                    },
                ],
                estimated_rows: 100_000,
            })
            .expect("register table");
        session
    }

    #[test]
    fn test_query_plan_to_sql_aaa() {
        // Arrange
        let plan = QueryPlan::from_table("events")
            .select(["id", "region"])
            .filter("region", FilterOp::Eq, LiteralValue::Text("us-east".into()))
            .order_by("id", SortOrder::Desc)
            .limit(50);

        // Act
        let sql = plan.to_sql().expect("render sql");

        // Assert
        assert_eq!(
            sql,
            "SELECT id, region FROM events WHERE region = 'us-east' ORDER BY id DESC LIMIT 50"
        );
    }

    #[test]
    fn test_validate_and_estimate_rejects_unknown_column_aaa() {
        // Arrange
        let session = sample_session();
        let plan = QueryPlan::from_table("events").select(["nonexistent"]);

        // Act
        let result = session.validate_and_estimate(&plan);

        // Assert
        assert_eq!(
            result,
            Err(DuckDbError::UnknownColumn {
                table: "events".to_string(),
                column: "nonexistent".to_string(),
            })
        );
    }

    #[test]
    fn test_sql_injection_identifier_rejected_aaa() {
        // Arrange
        let plan = QueryPlan::from_table("events; DROP TABLE users").select(["*"]);

        // Act
        let result = plan.to_sql();

        // Assert
        assert!(matches!(result, Err(DuckDbError::InvalidIdentifier(_))));
    }

    #[test]
    fn test_plan_cost_estimation_with_limit_aaa() {
        // Arrange
        let session = sample_session();
        let plan = QueryPlan::from_table("events")
            .select(["id", "latency_ms"])
            .filter("id", FilterOp::Gt, LiteralValue::Int(10))
            .order_by("latency_ms", SortOrder::Asc)
            .limit(25);

        // Act
        let cost = session.validate_and_estimate(&plan).expect("valid plan");

        // Assert
        assert_eq!(cost.estimated_output_rows, 25);
        assert!(cost.requires_sort);
        assert!(!cost.requires_aggregation);
    }

    #[test]
    fn test_group_by_sql_clause_aaa() {
        // Arrange
        let plan = QueryPlan::from_table("events")
            .select(["*"])
            .group_by(["region"]);
        // Act
        let sql = plan.to_sql().unwrap();
        // Assert
        assert!(sql.contains("GROUP BY region"));
        assert!(sql.starts_with("SELECT * FROM events"));
    }

    #[test]
    fn test_multiple_clauses_combined_aaa() {
        // Arrange
        let plan = QueryPlan::from_table("events")
            .select(["id"])
            .filter("latency_ms", FilterOp::Gte, LiteralValue::Float(10.5))
            .filter("region", FilterOp::Neq, LiteralValue::Text("eu".into()))
            .order_by("id", SortOrder::Asc)
            .limit(10);
        // Act
        let sql = plan.to_sql().unwrap();
        // Assert
        assert!(sql.contains("WHERE latency_ms >= 10.5 AND region != 'eu'"));
        assert!(sql.contains("ORDER BY id ASC"));
        assert!(sql.ends_with("LIMIT 10"));
    }

    #[test]
    fn test_empty_projection_rejected_aaa() {
        // Arrange
        let plan = QueryPlan::from_table("events");
        // Act / Assert
        assert!(matches!(plan.to_sql(), Err(DuckDbError::EmptyProjection)));
    }

    #[test]
    fn test_literal_text_single_quote_escaped_aaa() {
        // Arrange
        let plan = QueryPlan::from_table("t").select(["*"]).filter(
            "name",
            FilterOp::Eq,
            LiteralValue::Text("o'brien".into()),
        );
        // Act
        let sql = plan.to_sql().unwrap();
        // Assert
        assert!(sql.contains("'o''brien'"));
    }

    #[test]
    fn test_estimate_flags_aggregation_aaa() {
        // Arrange
        let mut session = AnalyticsSession::new(DuckDbConfig::default());
        session
            .register_table(TableSchema {
                name: "sales".into(),
                columns: vec![ColumnDef {
                    name: "amount".into(),
                    col_type: ColumnType::Float64,
                    nullable: true,
                }],
                estimated_rows: 1000,
            })
            .unwrap();
        let plan = QueryPlan::from_table("sales")
            .select(["amount"])
            .group_by(["amount"]);
        // Act
        let cost = session.validate_and_estimate(&plan).unwrap();
        // Assert
        assert!(cost.requires_aggregation);
        assert!(!cost.requires_sort);
        assert_eq!(cost.estimated_output_rows, 1000);
    }

    #[test]
    fn test_config_defaults_aaa() {
        // Arrange / Act
        let cfg = DuckDbConfig::default();
        // Assert
        assert_eq!(cfg.memory_limit_mb, 1024);
        assert_eq!(cfg.threads, 4);
        assert!(!cfg.read_only);
        assert!(cfg.database_path.is_none());
    }
}
