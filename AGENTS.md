# SigmaOS-duckdb — Agent Guidelines

## Component Purpose
DuckDB integration layer providing query planner wrappers, schema validation, and SQL generation for embedded analytics.

## Principles Applied
- Single Responsibility
- Error Handling
- Memory Safety
- Safe Concurrency

## Do Not
- Use unsafe code
- Hardcode credentials
- Skip error handling

## Testing
Run: cargo test

## Repository Skill

- Read `.agents/skills/sigmaos-duckdb-maintenance/SKILL.md` before changing code, tests, manifests, or documentation.
