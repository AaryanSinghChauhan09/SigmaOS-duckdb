# SigmaOS-duckdb

> DuckDB integration layer — query planner wrappers and embedded analytics in Rust

Embeds DuckDB-style analytical SQL into SigmaOS: a query planner wrapper
and typed result API for in-process analytics without a server.

## Details

- **Kind:** binary + library (`sigmaos-duckdb`)
- **Language:** Rust
- **Maturity:** implemented — see `COMPONENT.toml` for evidence
- **License:** GPL-3.0-or-later

## Build & Test

```sh
cargo build --release
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

## Usage

```sh
sigmaos-duckdb "<sql>" [--table NAME] [--rows N] [--limit N]
    [--where EXPR] [--group COL] [--order COL] [--schema|--plan]
```

Supports the common analytical surface: `SELECT`/`WHERE`/`GROUP BY`/
`ORDER BY`/`LIMIT`, typed columns (`int`, `bigint`, `float`, `double`,
`varchar`/`text`/`string`, `bool`/`boolean`, `timestamp`/`datetime`,
`null`), and explain-plan output.

## What's next

- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

## See Also

- [SigmaOS-trino](https://github.com/AaryanSinghChauhan09/SigmaOS-trino) —
  distributed SQL federation counterpart
- [SigmaOS-dbeaver](https://github.com/AaryanSinghChauhan09/SigmaOS-dbeaver)
