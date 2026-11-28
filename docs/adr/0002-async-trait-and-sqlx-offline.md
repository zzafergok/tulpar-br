# ADR 0002: async-trait Ports vs Native async fn in Trait

## Status

Accepted

## Context

Rust supports native `async fn` in traits, however `Arc<dyn Trait>` dynamic dispatch requires object-safe (`dyn`-compatible) traits when wiring concrete adapters inside `bins/server/src/composition.rs` and `AppState`.

## Decision

Outbound ports in `tulpar-domain` and `tulpar-application` use `#[async_trait::async_trait]` so services depend cleanly on `Arc<dyn Port>` without proliferating generic type parameters across `AppState` and Axum handlers.
