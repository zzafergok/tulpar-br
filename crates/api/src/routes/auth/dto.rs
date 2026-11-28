use secrecy::SecretString;
use serde::{Deserialize, Serialize};
use tulpar_application::auth::service::AuthOutput;
use tulpar_domain::user::entity::User;
use utoipa::ToSchema;
use uuid::Uuid;
use validator::Validate;

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct RegisterRequest {
    #[validate(email)]
    pub email: String,
    #[validate(length(min = 8, max = 128))]
    #[schema(value_type = String)]
    pub password: String,
    #[validate(length(min = 2, max = 50))]
    pub display_name: String,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct LoginRequest {
    #[validate(email)]
    pub email: String,
    #[validate(length(min = 8, max = 128))]
    pub password: String,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct RefreshRequest {
    #[validate(length(min = 16))]
    pub refresh_token: String,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct LogoutRequest {
    #[validate(length(min = 16))]
    pub refresh_token: String,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct VerifyEmailRequest {
    #[validate(length(min = 10))]
    pub token: String,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct ForgotPasswordRequest {
    #[validate(email)]
    pub email: String,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct ResetPasswordRequest {
    #[validate(length(min = 10))]
    pub token: String,
    #[validate(length(min = 8, max = 128))]
    pub new_password: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PublicUserDto {
    pub id: Uuid,
    pub email: String,
    pub display_name: String,
    pub role: String,
    pub email_verified: bool,
    pub created_at: String,
    pub updated_at: String,
}

impl From<User> for PublicUserDto {
    fn from(user: User) -> Self {
        Self {
            id: user.id.as_uuid(),
            email: user.email.to_string(),
            display_name: user.display_name.to_string(),
            role: user.role.to_string(),
            email_verified: user.email_verified,
            created_at: user.created_at.to_string(),
            updated_at: user.updated_at.to_string(),
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AuthResponseDto {
    pub user: PublicUserDto,
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in_secs: u64,
}

impl From<AuthOutput> for AuthResponseDto {
    fn from(out: AuthOutput) -> Self {
        Self {
            user: PublicUserDto::from(out.user),
            access_token: out.access_token,
            refresh_token: out.refresh_token,
            expires_in_secs: out.expires_in_secs,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct OkFlagDto {
    pub ok: bool,
}

#[must_use]
pub fn to_secret(value: String) -> SecretString {
    SecretString::from(value)
}
