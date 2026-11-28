use serde::{Deserialize, Serialize};
use tulpar_domain::common::ids::UserId;
use tulpar_domain::user::entity::Role;

use crate::error::PortError;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccessClaims {
    pub sub: UserId,
    pub role: Role,
    pub exp: i64,
    pub iat: i64,
    pub iss: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OneTimePurpose {
    EmailVerify,
    PasswordReset,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenPair {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in_secs: u64,
}

#[async_trait::async_trait]
pub trait TokenService: Send + Sync {
    fn issue_access_token(&self, user_id: UserId, role: Role) -> Result<(String, u64), PortError>;
    fn verify_access_token(&self, token: &str) -> Result<AccessClaims, PortError>;
    fn issue_one_time_token(
        &self,
        user_id: UserId,
        purpose: OneTimePurpose,
    ) -> Result<String, PortError>;
    fn verify_one_time_token(
        &self,
        token: &str,
        expected_purpose: OneTimePurpose,
    ) -> Result<UserId, PortError>;
    fn generate_refresh_token(&self) -> String;
    fn hash_refresh_token(&self, token: &str) -> String;
    fn constant_time_eq(&self, a: &str, b: &str) -> bool;
}
