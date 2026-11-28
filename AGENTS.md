# AGENTS.md — TULPAR-BR (Rust + Axum 0.8 + SQLx Hexagonal) Kuralları

> **Değişmez Test Konumu Kuralı:** Tüm entegrasyon/birim test dosyaları ilgili crate'in `tests/` klasöründe tutulur (`crates/domain/tests/`, `crates/application/tests/`, `crates/infrastructure/tests/`, `crates/api/tests/`). Production kaynak dosyaları içine `mod tests` gömmek yerine `tests/` dizini kullanılır.

Bu doküman; `tulpar-br` Cargo workspace şablonunda çalışan AI ajanları ve geliştiriciler için hexagonal bağımlılık sınırlarını, compiler/clippy güvenlik kurallarını, SQLx offline disiplinini ve test/doğrulama akışını tanımlar.

---

## 1. Hexagonal Mimari & Cargo Sınırları (Derleyici ile Zorlanır)

```text
bins/* ──► tulpar-api ──► tulpar-application ──► tulpar-domain
  │             │                   ▲
  └───────► tulpar-infrastructure ──┘ (port trait implementasyonları)
tulpar-shared ◄── hepsi (tulpar-domain hariç)
```

1. **Saf Domain (`crates/domain`):**
   - `sqlx`, `axum`, `tokio`, `redis`, `reqwest` veya herhangi bir I/O bağımlılığı `Cargo.toml` içine eklenemez.
   - Newtype ID'ler (`UserId`, `SessionId`, `SessionFamilyId`, `AuditLogId`, `OutboxEventId`) `Uuid::now_v7()` sarar; türler karıştırılamaz.
   - Value object'ler (`Email`, `RawPassword`, `DisplayName`) **"parse, don't validate"** ilkesiyle yalnızca geçerli veriyle oluşturulabilir.
   - Repository portları `#[async_trait::async_trait]` ile `dyn`-uyumlu tutulur (`Arc<dyn UserRepository>`).
2. **Application Katmanı (`crates/application`):**
   - `tulpar-infrastructure` veya `tulpar-api` bağımlılığı ekleyemez. Tüm dış dünya etkileşimi `src/ports/` trait'leri (`PasswordHasher`, `TokenService`, `CacheStore`, `Mailer`, `JobQueue`, `ObjectStorage`, `Clock`, `UnitOfWork`, `OutboxRepository`, `IdempotencyStore`) üzerinden yürütülür.
   - Çoklu yazmalar `run_in_tx(&self.uow, ...)` ile tek PostgreSQL transaction içine alınır; domain event'ler aynı transaction içinde `OutboxRepository` aracılığıyla yazılır.
3. **Infrastructure Katmanı (`crates/infrastructure`):**
   - Tüm SQL sorguları `sqlx::query!` / `sqlx::query_as!` ile compile-time doğrulanır; ham DB satırları (`rows.rs`) `TryFrom` / `From` ile domain entity'lerine dönüştürülür.
   - CPU-yoğun işlemler (`argon2` hash/verify) asla async executor'ı bloklamaz; `tokio::task::spawn_blocking` içinde çalışır.
4. **API Katmanı (`crates/api`):**
   - Axum 0.8 path sözdizimi `/{id}` ve native async `FromRequest`/`FromRequestParts` extractor'ları (`ValidatedJson`, `ValidatedQuery`, `CurrentUser`, `PaginationQuery`) kullanılır.
   - Tüm DTO'lar `utoipa::ToSchema` türetir; hassas alanlar (`password_hash`, refresh token hash) asla response DTO'ya sızdırılmaz.
   - Hata akışı açık dönüşümle işlenir: `DomainError` / `RepoError` -> `AppServiceError` -> `ApiError` -> JSON error envelope (`{ success: false, error: { code, message, details }, requestId }`); 5xx hatalarında istemciye genel mesaj dönülür, detay `tracing::error!` ile loglanır.
5. **Composition Root (`bins/server/src/composition.rs`):**
   - Somut adapter'lar (`PgUserRepository`, `Argon2Hasher`, `JwtTokenService`, `RedisCacheStore`, `ApalisJobQueue`) yalnızca `bins/server` ve `bins/worker` içinde birleştirilir.

---

## 2. Güvenlik, Lint & Performans Disiplini

- **`#![forbid(unsafe_code)]`:** Workspace genelinde `unsafe_code = "forbid"` ve `missing_debug_implementations = "warn"` aktiftir.
- **Production Panic Yasağı:** `[workspace.lints.clippy]` altında `pedantic`, `unwrap_used`, `expect_used`, `panic`, `todo`, `unimplemented`, `dbg_macro`, `print_stdout` ve `print_stderr` yasaktır (`tests/` hedefleri ile CLI/xtask hariç).
- **Secret Güvenliği:** Tüm gizli anahtarlar, DB/Redis URL'leri ve parola girdileri `secrecy::SecretString` taşır; `config/base.toml` ve `config/production.toml` dosyalarında secret tutulmaz (`APP__JWT__ACCESS_SECRET` vb. env'den gelir).
- **Auth & Timing Güvenliği:** Refresh token'lar 256-bit rastgele üretilir ve SHA-256 hash ile saklanır; `subtle::ConstantTimeEq` ile karşılaştırılır; iptal edilmiş token'ın yeniden kullanımında tüm `family_id` iptal edilir. Login'de kullanıcı bulunamazsa timing farkını önlemek için `verify_dummy` çalıştırılır.
- **Idempotency & Rate Limit & Graceful Shutdown:** `POST /api/v1/auth/register` üzerinde `Idempotency-Key` middleware'i, global `tower_governor` rate limit, `CatchPanicLayer` (`panic = "unwind"` — bkz. [ADR 0003](docs/adr/0003-panic-strategy-and-error-layering.md)) ve SIGINT/SIGTERM graceful shutdown korunur.

---

## 3. SQLx Offline Mod, Migration & Yeni Modül Üretimi

- **Önce Migration, Sonra `sqlx prepare`:** Şema değişikliğinde önce `migrations/*.up.sql` / `down.sql` yazılır, uygulanır (`cargo sqlx migrate run --source migrations`), ardından `.sqlx/` metadata dosyaları güncellenir (`cargo sqlx prepare --workspace -- --all-targets`). Production'da sunucu açılışında migration çalışmaz; ayrı adım olarak `tulpar-cli migrate` kullanılır.
- **Yeni Modül Üretimi:** Yeni özellik eklerken elle kopyalama yerine `cargo xtask create-module <snake_name>` komutu çalıştırılır; domain, application, infrastructure, api route, test ve migration dosyaları standart şablona göre üretilir.

---

## 4. Zorunlu Doğrulama Akışı

Her değişiklikten sonra aşağıdaki kontrollerin tamamı **0 uyarı ve 0 hata** ile geçmeden iş tamamlanmış sayılmaz:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
SQLX_OFFLINE=true cargo check --workspace
cargo sqlx prepare --workspace --check -- --all-targets
cargo nextest run --workspace
cargo llvm-cov nextest -p tulpar-domain -p tulpar-application --fail-under-lines 80
cargo deny check
cargo machete
cargo tree -p tulpar-domain -e normal   # sqlx/axum/tokio içermemeli
cargo tree -p tulpar-application -e normal # sqlx/axum içermemeli
```
