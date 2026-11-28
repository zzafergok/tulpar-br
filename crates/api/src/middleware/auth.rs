use axum::extract::{Request, State};
use axum::http::header::AUTHORIZATION;
use axum::middleware::Next;
use axum::response::Response;

use crate::error::ApiError;
use crate::extractors::current_user::CurrentUser;
use crate::state::AppState;

pub async fn require_auth(
    State(state): State<AppState>,
    mut req: Request,
    next: Next,
) -> Result<Response, ApiError> {
    let header_val = req
        .headers()
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .ok_or(ApiError::Unauthorized)?;

    let token = header_val
        .strip_prefix("Bearer ")
        .ok_or(ApiError::Unauthorized)?;

    let claims = state
        .token_service
        .verify_access_token(token)
        .map_err(|_| ApiError::Unauthorized)?;

    req.extensions_mut().insert(CurrentUser {
        user_id: claims.sub,
        role: claims.role,
    });

    Ok(next.run(req).await)
}
