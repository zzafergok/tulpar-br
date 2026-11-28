use axum::extract::Request;
use axum::middleware::Next;
use axum::response::Response;
use tulpar_domain::user::entity::Role;

use crate::error::ApiError;
use crate::extractors::current_user::CurrentUser;

pub async fn require_admin(req: Request, next: Next) -> Result<Response, ApiError> {
    let user = req
        .extensions()
        .get::<CurrentUser>()
        .copied()
        .ok_or(ApiError::Unauthorized)?;

    if user.role != Role::Admin {
        return Err(ApiError::Forbidden);
    }

    Ok(next.run(req).await)
}
