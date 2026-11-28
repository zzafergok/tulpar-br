use crate::error::PortError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresignedPut {
    pub upload_url: String,
    pub public_url: String,
    pub expires_in_secs: u64,
}

#[async_trait::async_trait]
pub trait ObjectStorage: Send + Sync {
    async fn presign_put(
        &self,
        key: &str,
        content_type: &str,
        expires_in_secs: u64,
    ) -> Result<PresignedPut, PortError>;

    async fn presign_get(&self, key: &str, expires_in_secs: u64) -> Result<String, PortError>;
}
