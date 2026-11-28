# ADR 0003: Release Panic Strategy, Error Layering, and SQLx Offline Mode

## Status

Accepted

## Decision

1. `[profile.release]` uses `lto = "thin"`, `codegen-units = 1`, `strip = true`, and `panic = "unwind"` so `tower_http::catch_panic::CatchPanicLayer` converts unexpected panics into standard HTTP 500 JSON envelopes rather than terminating the server process abruptly.
2. Production code denies `unwrap_used`, `expect_used`, `panic`, `todo`, `unimplemented`, `dbg_macro`, and `print_stdout`/`print_stderr` via `[workspace.lints.clippy]`.
3. Errors cross boundaries explicitly: `DomainError` / `RepoError` -> `AppServiceError` -> `ApiError`.
4. `.sqlx/` query metadata is generated via `cargo sqlx prepare --workspace -- --all-targets` and committed so Docker and CI compile cleanly under `SQLX_OFFLINE=true`.
