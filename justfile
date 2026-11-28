set dotenv-load := true

default:
    @just --list

dev:
    cargo watch -x "run --bin tulpar-server"

dev-worker:
    cargo watch -x "run --bin tulpar-worker"

fmt:
    cargo fmt --all

lint:
    cargo clippy --workspace --all-targets -- -D warnings

test:
    cargo nextest run --workspace

cov:
    cargo llvm-cov nextest --workspace --lcov --output-path lcov.info

up:
    docker compose up -d

down:
    docker compose down

db-migrate:
    cargo sqlx migrate run --source migrations

db-revert:
    cargo sqlx migrate revert --source migrations

db-reset:
    cargo xtask db-reset

sqlx-prepare:
    cargo sqlx prepare --workspace -- --all-targets

seed:
    cargo run --bin tulpar-cli -- seed

openapi:
    cargo run --bin tulpar-cli -- openapi-export --out docs/api/openapi.json

deny:
    cargo deny check

audit:
    cargo audit

machete:
    cargo machete

ci:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo nextest run --workspace
    SQLX_OFFLINE=true cargo check --workspace
    cargo sqlx prepare --workspace --check -- --all-targets
    cargo deny check
    cargo machete

docker-build:
    docker build -f docker/Dockerfile -t tulpar-br:latest .

module name:
    cargo xtask create-module {{name}}
