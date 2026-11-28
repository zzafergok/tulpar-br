use tulpar_domain::common::ids::UserId;
use tulpar_domain::user::entity::Role;

use tulpar_application::ports::token_service::TokenService;

#[must_use]
pub fn bearer_header_for(tokens: &dyn TokenService, user_id: UserId, role: Role) -> String {
    let (jwt, _) = tokens.issue_access_token(user_id, role).unwrap();
    format!("Bearer {jwt}")
}
