use serde::Deserialize;
use tulpar_domain::user::entity::Role;
use utoipa::ToSchema;
use validator::Validate;

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct UpdateMeRequest {
    #[validate(length(min = 2, max = 50))]
    pub display_name: String,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct AdminCreateUserRequest {
    #[validate(email)]
    pub email: String,
    #[validate(length(min = 8, max = 128))]
    pub password: String,
    #[validate(length(min = 2, max = 50))]
    pub display_name: String,
    pub role: Option<String>,
}

pub fn parse_role(role: Option<&str>) -> Result<Role, crate::error::ApiError> {
    match role {
        None => Ok(Role::User),
        Some(raw) => Ok(Role::try_from(raw)?),
    }
}
