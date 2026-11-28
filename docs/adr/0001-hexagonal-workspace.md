# ADR 0001: Hexagonal Workspace & Compiler-Enforced Boundaries

## Status

Accepted

## Decision

TULPAR-BR enforces Clean/Hexagonal dependency direction at compile time using a Cargo workspace:

- `tulpar-domain`: pure entities, newtype IDs (`UserId`, `SessionId`), value objects (`Email`, `RawPassword`, `DisplayName`), repository traits (`async-trait`), zero IO/HTTP/DB crates.
- `tulpar-application`: use-case services (`AuthService`, `UserService`, `AuditService`) and outbound port traits (`PasswordHasher`, `TokenService`, `CacheStore`, `Mailer`, `JobQueue`, `ObjectStorage`, `Clock`, `UnitOfWork`, `IdempotencyStore`).
- `tulpar-infrastructure`: PostgreSQL SQLx repositories, `Argon2Hasher`, `JwtTokenService`, Redis cache, Apalis worker queue, S3 storage, Lettre SMTP.
- `tulpar-api`: Axum 0.8 router, validated extractors, middleware, `utoipa` OpenAPI definitions.
- `bins/server` & `bins/worker`: composition roots assembling concrete adapters into `AppState`.

## Verification

CI checks `cargo tree -p tulpar-domain -e normal` and `cargo tree -p tulpar-application -e normal` so accidental dependency leakage fails the build.
