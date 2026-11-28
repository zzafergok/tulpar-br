use axum::extract::{Path, State};
use serde_json::json;
use tulpar_application::user::commands::{CreateUserCmd, UpdateProfileCmd};
use tulpar_application::user::queries::{GetUserQuery, ListUsersQuery};
use tulpar_domain::common::ids::UserId;
use tulpar_domain::common::pagination::Cursor;
use uuid::Uuid;

use crate::error::ApiError;
use crate::extractors::current_user::CurrentUser;
use crate::extractors::pagination::PaginationQuery;
use crate::extractors::validated_json::ValidatedJson;
use crate::extractors::validated_query::ValidatedQuery;
use crate::response::{ApiResponse, CreatedResponse};
use crate::routes::auth::dto::{OkFlagDto, PublicUserDto, to_secret};
use crate::routes::users::dto::{AdminCreateUserRequest, UpdateMeRequest, parse_role};
use crate::state::AppState;

#[utoipa::path(
    get,
    path = "/api/v1/users/me",
    tag = "Users",
    security(("bearer_auth" = [])),
    responses((status = 200, body = PublicUserDto))
)]
pub async fn get_me(
    State(state): State<AppState>,
    current: CurrentUser,
) -> Result<ApiResponse<PublicUserDto>, ApiError> {
    let user = state
        .user_service
        .get_by_id(GetUserQuery {
            user_id: current.user_id,
        })
        .await?;
    Ok(ApiResponse::ok(PublicUserDto::from(user)))
}

#[utoipa::path(
    patch,
    path = "/api/v1/users/me",
    tag = "Users",
    security(("bearer_auth" = [])),
    request_body = UpdateMeRequest,
    responses((status = 200, body = PublicUserDto))
)]
pub async fn update_me(
    State(state): State<AppState>,
    current: CurrentUser,
    ValidatedJson(req): ValidatedJson<UpdateMeRequest>,
) -> Result<ApiResponse<PublicUserDto>, ApiError> {
    let user = state
        .user_service
        .update_profile(UpdateProfileCmd {
            user_id: current.user_id,
            display_name: req.display_name,
        })
        .await?;
    Ok(ApiResponse::ok(PublicUserDto::from(user)))
}

#[utoipa::path(
    get,
    path = "/api/v1/users",
    tag = "Users",
    security(("bearer_auth" = [])),
    responses((status = 200, body = Vec<PublicUserDto>))
)]
pub async fn list_users(
    State(state): State<AppState>,
    ValidatedQuery(pagination): ValidatedQuery<PaginationQuery>,
) -> Result<ApiResponse<Vec<PublicUserDto>>, ApiError> {
    let page = state
        .user_service
        .list(ListUsersQuery {
            cursor: Cursor::from(pagination),
        })
        .await?;
    let items: Vec<PublicUserDto> = page.items.into_iter().map(PublicUserDto::from).collect();
    Ok(ApiResponse::with_meta(
        items,
        json!({
            "next_cursor": page.next_cursor,
            "has_more": page.has_more,
        }),
    ))
}

#[utoipa::path(
    get,
    path = "/api/v1/users/{id}",
    tag = "Users",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "User UUID")),
    responses(
        (status = 200, body = PublicUserDto),
        (status = 404, description = "User not found")
    )
)]
pub async fn get_user_by_id(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<ApiResponse<PublicUserDto>, ApiError> {
    let user = state
        .user_service
        .get_by_id(GetUserQuery {
            user_id: UserId::from_uuid(id),
        })
        .await?;
    Ok(ApiResponse::ok(PublicUserDto::from(user)))
}

#[utoipa::path(
    post,
    path = "/api/v1/users",
    tag = "Users",
    security(("bearer_auth" = [])),
    request_body = AdminCreateUserRequest,
    responses((status = 201, body = PublicUserDto))
)]
pub async fn admin_create_user(
    State(state): State<AppState>,
    ValidatedJson(req): ValidatedJson<AdminCreateUserRequest>,
) -> Result<CreatedResponse<PublicUserDto>, ApiError> {
    let role = parse_role(req.role.as_deref())?;
    let user = state
        .user_service
        .admin_create(CreateUserCmd {
            email: req.email,
            password: to_secret(req.password),
            display_name: req.display_name,
            role,
        })
        .await?;
    Ok(CreatedResponse(ApiResponse::ok(PublicUserDto::from(user))))
}

#[utoipa::path(
    delete,
    path = "/api/v1/users/{id}",
    tag = "Users",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "User UUID")),
    responses((status = 200, body = OkFlagDto))
)]
pub async fn delete_user(
    State(state): State<AppState>,
    current: CurrentUser,
    Path(id): Path<Uuid>,
) -> Result<ApiResponse<OkFlagDto>, ApiError> {
    state
        .user_service
        .soft_delete(current.user_id, UserId::from_uuid(id))
        .await?;
    Ok(ApiResponse::ok(OkFlagDto { ok: true }))
}
