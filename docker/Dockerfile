FROM lukemathwalker/cargo-chef:latest-rust-1 AS chef
WORKDIR /app

FROM chef AS planner
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS builder
COPY --from=planner /app/recipe.json recipe.json
RUN cargo chef cook --release --recipe-path recipe.json

COPY . .
ENV SQLX_OFFLINE=true
RUN cargo build --release --bin tulpar-server --bin tulpar-worker --bin tulpar-cli

FROM gcr.io/distroless/cc-debian12:nonroot AS runtime
WORKDIR /app
USER nonroot:nonroot

COPY --from=builder --chown=nonroot:nonroot /app/target/release/tulpar-server /usr/local/bin/tulpar-server
COPY --from=builder --chown=nonroot:nonroot /app/target/release/tulpar-worker /usr/local/bin/tulpar-worker
COPY --from=builder --chown=nonroot:nonroot /app/target/release/tulpar-cli /usr/local/bin/tulpar-cli
COPY --from=builder --chown=nonroot:nonroot /app/config /app/config
COPY --from=builder --chown=nonroot:nonroot /app/migrations /app/migrations

EXPOSE 3002
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
  CMD ["/usr/local/bin/tulpar-cli", "healthcheck"]

ENTRYPOINT ["/usr/local/bin/tulpar-server"]
