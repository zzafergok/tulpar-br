use std::future::{Future, ready};

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use tulpar_domain::common::ids::UserId;
use tulpar_domain::user::entity::Role;

use crate::error::ApiError;

#[derive(Debug, Clone, Copy)]
pub struct CurrentUser {
    pub user_id: UserId,
    pub role: Role,
}

impl<S> FromRequestParts<S> for CurrentUser
where
    S: Send + Sync,
{
    type Rejection = ApiError;

    fn from_request_parts(
        parts: &mut Parts,
        _state: &S,
    ) -> impl Future<Output = Result<Self, Self::Rejection>> + Send {
        ready(
            parts
                .extensions
                .get::<Self>()
                .copied()
                .ok_or(ApiError::Unauthorized),
        )
    }
}
