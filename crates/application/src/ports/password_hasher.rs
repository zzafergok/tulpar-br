use secrecy::SecretString;

use crate::error::PortError;

#[async_trait::async_trait]
pub trait PasswordHasher: Send + Sync {
    async fn hash(&self, password: SecretString) -> Result<String, PortError>;
    async fn verify(&self, password: SecretString, hash: String) -> Result<bool, PortError>;
    async fn verify_dummy(&self, password: SecretString) -> Result<(), PortError>;
}
