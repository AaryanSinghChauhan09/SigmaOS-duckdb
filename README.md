# SigmaOS-duckdb

DuckDB integration layer — query planner wrappers and embedded analytics in Rust for SigmaOS.

## Features

- Strongly-typed `QueryPlan` builder with projection, filter, grouping, sorting, and limit clauses
- Schema-aware plan validation against registered table definitions
- Safe SQL identifier validation and SQL generation
- Cost estimation for embedded analytical workloads

## Usage

```bash
cargo run -- sample-plan
cargo test
```

## License

GPL-3.0-or-later

## See Also

Related SigmaOS **big-data** repositories:

- [SigmaOS-trino](../SigmaOS-trino/README.md) — Trino/Presto distributed SQL query federation client in Rust
