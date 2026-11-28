use tulpar_application::error::PortError;
use tulpar_application::ports::idempotency::{CachedIdempotentResponse, IdempotencyStore};

#[derive(Debug, Clone)]
pub struct PgIdempotencyStore {
    pool: sqlx::PgPool,
}

impl PgIdempotencyStore {
    #[must_use]
    pub const fn new(pool: sqlx::PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait::async_trait]
impl IdempotencyStore for PgIdempotencyStore {
    async fn get(&self, key: &str) -> Result<Option<CachedIdempotentResponse>, PortError> {
        let row = sqlx::query!(
            r#"
            SELECT request_hash, status_code, body_json
            FROM idempotency_keys
            WHERE key = $1 AND expires_at > NOW()
            "#,
            key
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| PortError::Cache(e.to_string()))?;

        Ok(row.map(|r| CachedIdempotentResponse {
            request_hash: r.request_hash,
            status_code: u16::try_from(r.status_code).unwrap_or(200),
            body_json: r.body_json,
        }))
    }

    async fn put(
        &self,
        key: &str,
        record: &CachedIdempotentResponse,
        ttl_secs: u64,
    ) -> Result<(), PortError> {
        let status_code = i16::try_from(record.status_code).unwrap_or(200);
        let ttl_secs_f64 = f64::from(u32::try_from(ttl_secs).unwrap_or(86_400));
        sqlx::query!(
            r#"
            INSERT INTO idempotency_keys (key, request_hash, status_code, body_json, expires_at)
            VALUES ($1, $2, $3, $4, NOW() + make_interval(secs => $5::double precision))
            ON CONFLICT (key) DO NOTHING
            "#,
            key,
            record.request_hash,
            status_code,
            record.body_json,
            ttl_secs_f64
        )
        .execute(&self.pool)
        .await
        .map_err(|e| PortError::Cache(e.to_string()))?;

        Ok(())
    }
}
