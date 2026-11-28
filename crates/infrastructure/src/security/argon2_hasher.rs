use argon2::{Argon2, PasswordHash, PasswordHasher as _, PasswordVerifier as _};
use secrecy::{ExposeSecret as _, SecretString};
use tulpar_application::error::PortError;
use tulpar_application::ports::password_hasher::PasswordHasher;

const DUMMY_ARGON2_HASH: &str = "$argon2id$v=19$m=19456,t=2,p=1$c2FsdHNhbHRzYWx0c2FsdA$1n7L4l3k0L5R8eR5l1n7L4l3k0L5R8eR5l1n7L4l3k0";

#[derive(Debug, Clone, Copy, Default)]
pub struct Argon2Hasher;

#[async_trait::async_trait]
impl PasswordHasher for Argon2Hasher {
    async fn hash(&self, password: SecretString) -> Result<String, PortError> {
        tokio::task::spawn_blocking(move || {
            Argon2::default()
                .hash_password(password.expose_secret().as_bytes())
                .map(|h| h.to_string())
                .map_err(|_| PortError::Hashing)
        })
        .await
        .map_err(|_| PortError::Hashing)?
    }

    async fn verify(&self, password: SecretString, hash: String) -> Result<bool, PortError> {
        tokio::task::spawn_blocking(move || {
            let Ok(parsed) = PasswordHash::new(&hash) else {
                return Ok(false);
            };
            Ok(Argon2::default()
                .verify_password(password.expose_secret().as_bytes(), &parsed)
                .is_ok())
        })
        .await
        .map_err(|_| PortError::Hashing)?
    }

    async fn verify_dummy(&self, password: SecretString) -> Result<(), PortError> {
        let _ = self
            .verify(password, String::from(DUMMY_ARGON2_HASH))
            .await?;
        Ok(())
    }
}
