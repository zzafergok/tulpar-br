# TULPAR-BR (Backend Rust)

**TULPAR-BR**; **Rust (edition 2024), Axum 0.8, SQLx 0.9 (PostgreSQL), Tokio, Redis / Apalis, `tower-http`, `utoipa` OpenAPI ve Hexagonal (Ports & Adapters)** mimarisi üzerine kurulu, bağımlılık yönünü derleyici seviyesinde zorlayan production-ready backend başlangıç şablonudur.

---

## İçindekiler

- [TULPAR-BR (Backend Rust)](#tulpar-br-backend-rust)
  - [İçindekiler](#i̇çindekiler)
  - [Mimari ve Crate Bağımlılık Grafiği](#mimari-ve-crate-bağımlılık-grafiği)
  - [Teknoloji Yığını](#teknoloji-yığını)
  - [Klasör Yapısı](#klasör-yapısı)
  - [Önkoşullar ve Hızlı Başlangıç](#önkoşullar-ve-hızlı-başlangıç)
    - [Gereksinimler](#gereksinimler)
    - [Kurulum](#kurulum)
  - [Kilit İş Akışları](#kilit-i̇ş-akışları)
    - [1. Yeni Modül Ekleme (`cargo xtask create-module`)](#1-yeni-modül-ekleme-cargo-xtask-create-module)
    - [2. SQLx Offline Workflow (`.sqlx/`)](#2-sqlx-offline-workflow-sqlx)
    - [3. Hata Katmanlaşması ve Response Zarfı](#3-hata-katmanlaşması-ve-response-zarfı)
  - [Konfigürasyon ve Ortam Değişkenleri](#konfigürasyon-ve-ortam-değişkenleri)
  - [Test Stratejisi ve Komutlar (`justfile`)](#test-stratejisi-ve-komutlar-justfile)
  - [Observability, Deployment ve ADR Kayıtları](#observability-deployment-ve-adr-kayıtları)
  - [📄 Lisans](#-lisans)

---

## Mimari ve Crate Bağımlılık Grafiği

Node/TypeScript şablonlarındaki ESLint katman kurallarını burada **doğrudan Cargo derleyicisi** zorlar: `tulpar-domain` paketinin `Cargo.toml` dosyasında `sqlx` veya `axum` olmadığı için bunları import etmesi fiziksel olarak imkansızdır.

```text
bins/* ──► tulpar-api ──► tulpar-application ──► tulpar-domain
  │             │                   ▲
  └───────► tulpar-infrastructure ──┘ (port trait implementasyonları)
tulpar-shared ◄── hepsi (tulpar-domain hariç)
```

- **`crates/domain`:** Saf iş mantığı; newtype ID'ler (`UserId`, `SessionId`), value object'ler (`Email`, `RawPassword`, `DisplayName`), `DomainError` / `RepoError` ve port trait'leri (`UserRepository`, `SessionRepository`, `AuditRepository`).
- **`crates/application`:** Use-case servisleri (`AuthService`, `UserService`, `AuditService`) ve dış portlar (`PasswordHasher`, `TokenService`, `CacheStore`, `Mailer`, `JobQueue`, `ObjectStorage`, `Clock`, `UnitOfWork`, `OutboxRepository`, `IdempotencyStore`).
- **`crates/infrastructure`:** SQLx repository implementasyonları (`PgUserRepository`, `PgSessionRepository`, `PgAuditRepository`, `PgOutboxRepository`, `PgIdempotencyStore`, `PgUnitOfWork`), `spawn_blocking` içinde `Argon2Hasher`, `JwtTokenService`, Redis cache, Apalis worker kuyruğu, Lettre SMTP ve AWS SDK S3 presigned URL adaptörleri.
- **`crates/api`:** Axum 0.8 router (`/{id}` sözdizimi), extractor'lar (`ValidatedJson`, `ValidatedQuery`, `CurrentUser`), middleware katmanı (`require_auth`, `require_admin`, `enforce_idempotency`, `tower_governor` rate limit, `inject_error_request_id`) ve Scalar UI (`/docs`).
- **`crates/shared` & `crates/test-utils`:** `figment` + `secrecy` ayarları, Tracing + OpenTelemetry OTLP, Prometheus metrikleri ve in-memory test fake'leri.
- **`bins/{server,worker,cli}` & `xtask`:** HTTP sunucusu (`tulpar-server`), arka plan worker (`tulpar-worker`), CLI (`tulpar-cli`) ve modül üreticisi (`cargo xtask`).

---

## Teknoloji Yığını

- **Dil & Runtime:** Rust stable (`edition = "2024"`, `rust-toolchain.toml`), Tokio
- **Web & Middleware:** Axum `0.8`, Tower, `tower-http` (`RequestId`, `TraceLayer`, `Timeout`, `CatchPanic`, `Compression`, `RequestBodyLimit`, `Cors`), `tower_governor`
- **Veritabanı:** PostgreSQL + SQLx `0.9` (`query!` / `query_as!` compile-time doğrulama, offline `.sqlx/` modu, up/down migration'lar)
- **Güvenlik:** `jsonwebtoken` (HS256), `argon2` (`spawn_blocking`), `sha2`, `subtle` (constant-time karşılaştırma), `secrecy::SecretString`
- **Queue, Cache & Storage:** `deadpool-redis`, `apalis` + `apalis-redis`, `aws-sdk-s3` (presigned PUT/GET), `lettre` (SMTP / Console fallback)
- **Doğrulama & OpenAPI:** `serde`, `validator` (derive), `utoipa` + `utoipa-scalar`
- **Gözlemlenebilirlik:** `tracing` + `tracing-subscriber` (local pretty, prod JSON) + OpenTelemetry OTLP + `metrics` + Prometheus (`/metrics`)
- **Kalite & Test:** `clippy` (pedantic + `unwrap_used`/`expect_used`/`panic` deny), `rustfmt`, `cargo-nextest`, `#[sqlx::test]`, `proptest`, `fake`, `cargo-deny`, `cargo-audit`, `cargo-machete`, `cargo-llvm-cov`

---

## Klasör Yapısı

```text
tulpar-br/
├── .cargo/config.toml              # cargo xtask alias & build notları
├── .github/workflows/              # ci.yml, release.yml (cargo-chef), audit.yml
├── .sqlx/                          # Commit edilen offline query metadata'sı (CI DB'siz derler)
├── config/                         # base.toml, local.toml, test.toml, production.toml (secret yok)
├── migrations/                     # 20260101000000_init.{up,down}.sql
├── docker/                         # Dockerfile (cargo-chef -> distroless/cc non-root), Dockerfile.dev
├── docs/
│   ├── adr/                        # 0001-hexagonal-workspace, 0002-async-trait-and-sqlx-offline, 0003-panic-strategy-and-error-layering
│   └── runbooks/                   # deploy.md, incident.md
├── crates/{domain,application,infrastructure,api,shared,test-utils}/
├── bins/{server,worker,cli}/
├── xtask/                          # create-module, ci, db-reset
├── docker-compose.yml              # postgres, redis, mailpit, minio, jaeger
├── Cargo.toml  justfile  deny.toml  clippy.toml  rustfmt.toml
└── README.md  AGENTS.md
```

---

## Önkoşullar ve Hızlı Başlangıç

### Gereksinimler

- Rust stable (`rustup`), `clippy`, `rustfmt`
- Araçlar: `just`, `sqlx-cli`, `cargo-nextest`, `cargo-deny`, `cargo-audit`, `cargo-machete`, `cargo-llvm-cov`
- Altyapı: PostgreSQL 14+ ve Redis 7+ (Docker Compose ile veya lokal servislerle)

### Kurulum

```bash
cd tulpar-br
cp .env.example .env

# 1. Docker Compose ile Postgres, Redis, Mailpit, MinIO ve Jaeger'i başlatın
just up

# 2. Migration'ları uygulayın ve başlangıç kullanıcılarını yazın
just db-migrate
just seed            # demo@tulpar.dev ve admin@tulpar.dev (Password123!)

# 3. API sunucusu ve arka plan worker'ını başlatın
cargo run --bin tulpar-server
# ikinci terminalde:
cargo run --bin tulpar-worker
```

- **OpenAPI / Scalar UI:** `http://127.0.0.1:3002/docs`
- **Health Probes:** `GET /health/live` (`200`) ve `GET /health/ready` (`200` DB + Redis sağlığı)
- **Prometheus Metrics:** `GET /metrics` (production config'de kapalıdır)
- **Mailpit UI:** `http://127.0.0.1:8025` | **Jaeger UI:** `http://127.0.0.1:16686`

---

## Kilit İş Akışları

### 1. Yeni Modül Ekleme (`cargo xtask create-module`)

```bash
cargo xtask create-module products
```

Bu komut tek seferde şunları üretir:

- `crates/domain/src/products/{mod,entity,repository}.rs` + `crates/domain/tests/products_tests.rs`
- `crates/application/src/products/{mod,service}.rs`
- `crates/infrastructure/src/persistence/products_repo.rs`
- `crates/api/src/routes/products/{mod,handlers,dto}.rs`
- `migrations/<timestamp>_create_products.{up,down}.sql`

Ardından route'u `crates/api/src/router.rs` içine `.nest("/products", ...)` ile bağlayın.

### 2. SQLx Offline Workflow (`.sqlx/`)

`sqlx::query!` / `query_as!` makroları geliştirme sırasında canlı PostgreSQL'e karşı doğrulanır, CI ve Docker build aşamalarında ise **DB olmadan** derlenir:

```bash
# Yeni migration veya sorgu ekledikten sonra:
just db-migrate
just sqlx-prepare

# DB bağlantısı olmadan doğrulama:
SQLX_OFFLINE=true cargo build --workspace
cargo sqlx prepare --workspace --check -- --all-targets
```

### 3. Hata Katmanlaşması ve Response Zarfı

- **Başarılı Yanıt:** `{ "success": true, "data": ..., "meta"?: ... }`
- **Hata Yanıtı:** `{ "success": false, "error": { "code": "...", "message": "...", "details": ... }, "requestId": "..." }`
- Katman geçişi: `DomainError` / `RepoError` → `AppServiceError` → `ApiError` (`IntoResponse`). 5xx hatalarında iç detay gizlenir, tam hata `tracing` ile loglanır.

---

## Konfigürasyon ve Ortam Değişkenleri

`crates/shared/src/config.rs` yapılandırmayı sırayla birleştirir:

1. `config/base.toml` (gizli bilgi içermez)
2. `config/<APP_ENV>.toml` (`local`, `test`, `production`)
3. `APP__` ön ekli ortam değişkenleri (`__` ayırıcılı, örn. `APP__DATABASE__URL`, `APP__JWT__ACCESS_SECRET`, `APP__JWT__REFRESH_SECRET`, `APP__REDIS__URL`).
4. `sqlx-cli` komutları (`just db-migrate`, `just sqlx-prepare`) için kök `.env` içindeki `DATABASE_URL` kullanılır.

Tüm secret alanlar `SecretString` olarak tutulur; `Debug` çıktısında asla açık değer görünmez.

---

## Test Stratejisi ve Komutlar (`justfile`)

- **`crates/domain/tests/`:** Saf unit testler + `proptest` value object doğrulamaları.
- **`crates/application/tests/`:** Her portun elle yazılmış in-memory fake'leriyle service testleri (timing-attack koruması, refresh rotation & reuse revocation, soft delete, transactional outbox).
- **`crates/infrastructure/tests/`:** `#[sqlx::test(migrations = "../../migrations")]` ile test başına izole gerçek PostgreSQL testleri.
- **`crates/api/tests/`:** `tower::ServiceExt::oneshot` ile tam router unit/entegre akışları (validation 422, RBAC 403/200, Idempotency-Key, real Postgres E2E akışı).

```bash
just fmt          # cargo fmt --all
just lint         # cargo clippy --workspace --all-targets -- -D warnings
just test         # cargo nextest run --workspace
just cov          # cargo llvm-cov nextest --workspace
just deny         # cargo deny check (lisans & advisory)
just audit        # cargo audit
just machete      # cargo machete (kullanılmayan bağımlılık)
just openapi      # docs/api/openapi.json export
just ci           # tüm CI kapısını yerelde çalıştır
```

---

## Observability, Deployment ve ADR Kayıtları

- **Container Build:** [docker/Dockerfile](docker/Dockerfile) `cargo-chef` cache katmanı ile derler ve `gcr.io/distroless/cc-debian12:nonroot` üzerinde `tulpar-cli healthcheck` ile çalışır.
- **ADR Kayıtları:** [ADR 0001 — Hexagonal Workspace](docs/adr/0001-hexagonal-workspace.md), [ADR 0002 — async-trait Ports](docs/adr/0002-async-trait-and-sqlx-offline.md), [ADR 0003 — Panic Strategy & SQLx Offline](docs/adr/0003-panic-strategy-and-error-layering.md).
- **Runbooks:** [Deploy Runbook](docs/runbooks/deploy.md), [Incident Runbook](docs/runbooks/incident.md).

---

## 🚀 CLI Kullanımı ve Sürümleme (Roadmap)

Bu şablon doğrudan klonlanabileceği gibi **`create-tulpar` CLI** üzerinden tekli proje veya full-stack kombinasyon (Backend + Web + Mobil) olarak da başlatılabilir:

```bash
npx create-tulpar my-app --template tulpar-br
```

- **Mevcut Durum:** CLI şu aşamada doğrudan `main` dalının en güncel halini çeker.
- **Planlanan Geliştirme (Tag Bazlı Sürümleme):** İleriki geliştirme aşamasında tüm `tulpar-*` repolarında Git tag/release bazlı sürümleme (`v1.0.0` vb.) devreye alınacak; CLI üzerinden belirli bir sürüm etiketine sabitleme desteği eklenecektir.

---

## 📄 Lisans

Bu proje [MIT Lisansı](LICENSE) altında lisanslanmıştır. Ticari veya kişisel tüm projelerinizde serbestçe kullanabilir, değiştirebilir ve dağıtabilirsiniz.
