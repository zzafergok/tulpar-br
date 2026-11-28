use crate::error::PortError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CachedIdempotentResponse {
    pub request_hash: String,
    pub status_code: u16,
    pub body_json: String,
}

#[async_trait::async_trait]
pub trait IdempotencyStore: Send + Sync {
    async fn get(&self, key: &str) -> Result<Option<CachedIdempotentResponse>, PortError>;
    async fn put(
        &self,
        key: &str,
        record: &CachedIdempotentResponse,
        ttl_secs: u64,
    ) -> Result<(), PortError>;
}
