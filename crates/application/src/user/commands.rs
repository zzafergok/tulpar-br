use secrecy::SecretString;
use tulpar_domain::common::ids::UserId;
use tulpar_domain::user::entity::Role;

#[derive(Debug, Clone)]
pub struct CreateUserCmd {
    pub email: String,
    pub password: SecretString,
    pub display_name: String,
    pub role: Role,
}

#[derive(Debug, Clone)]
pub struct UpdateProfileCmd {
    pub user_id: UserId,
    pub display_name: String,
}
