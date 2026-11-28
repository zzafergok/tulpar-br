use crate::error::PortError;

#[async_trait::async_trait]
pub trait CacheStore: Send + Sync {
    async fn get(&self, key: &str) -> Result<Option<String>, PortError>;
    async fn set(&self, key: &str, value: &str, ttl_secs: u64) -> Result<(), PortError>;
    async fn del(&self, key: &str) -> Result<(), PortError>;
}
