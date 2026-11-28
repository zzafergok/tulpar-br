use axum::extract::State;
use axum::http::HeaderMap;
use axum::http::header::USER_AGENT;
use tulpar_application::auth::commands::{LoginCmd, RefreshCmd, RegisterCmd, ResetPasswordCmd};

use crate::error::ApiError;
use crate::extractors::current_user::CurrentUser;
use crate::extractors::validated_json::ValidatedJson;
use crate::response::{ApiResponse, CreatedResponse};
use crate::routes::auth::dto::{
    AuthResponseDto, ForgotPasswordRequest, LoginRequest, LogoutRequest, OkFlagDto, RefreshRequest,
    RegisterRequest, ResetPasswordRequest, VerifyEmailRequest, to_secret,
};
use crate::state::AppState;

fn user_agent_header(headers: &HeaderMap) -> Option<String> {
    headers
        .get(USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned)
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/register",
    tag = "Auth",
    request_body = RegisterRequest,
    responses(
        (status = 201, description = "User registered", body = AuthResponseDto),
        (status = 409, description = "Email already registered"),
        (status = 422, description = "Validation error")
    )
)]
pub async fn register(
    State(state): State<AppState>,
    headers: HeaderMap,
    ValidatedJson(req): ValidatedJson<RegisterRequest>,
) -> Result<CreatedResponse<AuthResponseDto>, ApiError> {
    let out = state
        .auth_service
        .register(RegisterCmd {
            email: req.email,
            password: to_secret(req.password),
            display_name: req.display_name,
            user_agent: user_agent_header(&headers),
        })
        .await?;
    Ok(CreatedResponse(ApiResponse::ok(AuthResponseDto::from(out))))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/login",
    tag = "Auth",
    request_body = LoginRequest,
    responses(
        (status = 200, description = "Authenticated", body = AuthResponseDto),
        (status = 401, description = "Invalid credentials")
    )
)]
pub async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    ValidatedJson(req): ValidatedJson<LoginRequest>,
) -> Result<ApiResponse<AuthResponseDto>, ApiError> {
    let out = state
        .auth_service
        .login(LoginCmd {
            email: req.email,
            password: to_secret(req.password),
            user_agent: user_agent_header(&headers),
        })
        .await?;
    Ok(ApiResponse::ok(AuthResponseDto::from(out)))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/refresh",
    tag = "Auth",
    request_body = RefreshRequest,
    responses(
        (status = 200, description = "Token rotated", body = AuthResponseDto),
        (status = 401, description = "Session invalid or reuse detected")
    )
)]
pub async fn refresh(
    State(state): State<AppState>,
    headers: HeaderMap,
    ValidatedJson(req): ValidatedJson<RefreshRequest>,
) -> Result<ApiResponse<AuthResponseDto>, ApiError> {
    let out = state
        .auth_service
        .refresh(RefreshCmd {
            refresh_token: req.refresh_token,
            user_agent: user_agent_header(&headers),
        })
        .await?;
    Ok(ApiResponse::ok(AuthResponseDto::from(out)))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/logout",
    tag = "Auth",
    request_body = LogoutRequest,
    responses((status = 200, body = OkFlagDto))
)]
pub async fn logout(
    State(state): State<AppState>,
    ValidatedJson(req): ValidatedJson<LogoutRequest>,
) -> Result<ApiResponse<OkFlagDto>, ApiError> {
    state.auth_service.logout(&req.refresh_token).await?;
    Ok(ApiResponse::ok(OkFlagDto { ok: true }))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/logout-all",
    tag = "Auth",
    security(("bearer_auth" = [])),
    responses((status = 200, body = OkFlagDto))
)]
pub async fn logout_all(
    State(state): State<AppState>,
    current: CurrentUser,
) -> Result<ApiResponse<OkFlagDto>, ApiError> {
    state.auth_service.logout_all(current.user_id).await?;
    Ok(ApiResponse::ok(OkFlagDto { ok: true }))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/verify-email/request",
    tag = "Auth",
    security(("bearer_auth" = [])),
    responses((status = 200, description = "Verification token issued"))
)]
pub async fn request_verification(
    State(state): State<AppState>,
    current: CurrentUser,
) -> Result<ApiResponse<OkFlagDto>, ApiError> {
    let _token = state
        .auth_service
        .issue_verification_token(current.user_id)?;
    Ok(ApiResponse::ok(OkFlagDto { ok: true }))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/verify-email",
    tag = "Auth",
    request_body = VerifyEmailRequest,
    responses((status = 200, body = OkFlagDto))
)]
pub async fn verify_email(
    State(state): State<AppState>,
    ValidatedJson(req): ValidatedJson<VerifyEmailRequest>,
) -> Result<ApiResponse<OkFlagDto>, ApiError> {
    state.auth_service.verify_email(&req.token).await?;
    Ok(ApiResponse::ok(OkFlagDto { ok: true }))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/forgot-password",
    tag = "Auth",
    request_body = ForgotPasswordRequest,
    responses((status = 200, body = OkFlagDto))
)]
pub async fn forgot_password(
    State(state): State<AppState>,
    ValidatedJson(req): ValidatedJson<ForgotPasswordRequest>,
) -> Result<ApiResponse<OkFlagDto>, ApiError> {
    state.auth_service.forgot_password(&req.email).await?;
    Ok(ApiResponse::ok(OkFlagDto { ok: true }))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/reset-password",
    tag = "Auth",
    request_body = ResetPasswordRequest,
    responses((status = 200, body = OkFlagDto))
)]
pub async fn reset_password(
    State(state): State<AppState>,
    ValidatedJson(req): ValidatedJson<ResetPasswordRequest>,
) -> Result<ApiResponse<OkFlagDto>, ApiError> {
    state
        .auth_service
        .reset_password(ResetPasswordCmd {
            token: req.token,
            new_password: to_secret(req.new_password),
        })
        .await?;
    Ok(ApiResponse::ok(OkFlagDto { ok: true }))
}
