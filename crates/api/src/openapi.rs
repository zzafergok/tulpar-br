use axum::Router;
use utoipa::openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme};
use utoipa::{Modify, OpenApi};
use utoipa_scalar::{Scalar, Servable as _};

use crate::routes::auth::dto::{
    AuthResponseDto, ForgotPasswordRequest, LoginRequest, LogoutRequest, OkFlagDto, PublicUserDto,
    RefreshRequest, RegisterRequest, ResetPasswordRequest, VerifyEmailRequest,
};
use crate::routes::health::HealthStatus;
use crate::routes::users::dto::{AdminCreateUserRequest, UpdateMeRequest};
use crate::state::AppState;

struct SecurityAddon;

impl Modify for SecurityAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        if let Some(components) = openapi.components.as_mut() {
            components.add_security_scheme(
                "bearer_auth",
                SecurityScheme::Http(
                    HttpBuilder::new()
                        .scheme(HttpAuthScheme::Bearer)
                        .bearer_format("JWT")
                        .build(),
                ),
            );
        }
    }
}

#[derive(Debug, OpenApi)]
#[openapi(
    info(
        title = "TULPAR-BR API",
        version = "1.0.0",
        description = "Rust + Axum 0.8 + SQLx Hexagonal Backend Boilerplate"
    ),
    paths(
        crate::routes::health::live,
        crate::routes::health::ready,
        crate::routes::auth::handlers::register,
        crate::routes::auth::handlers::login,
        crate::routes::auth::handlers::refresh,
        crate::routes::auth::handlers::logout,
        crate::routes::auth::handlers::logout_all,
        crate::routes::auth::handlers::request_verification,
        crate::routes::auth::handlers::verify_email,
        crate::routes::auth::handlers::forgot_password,
        crate::routes::auth::handlers::reset_password,
        crate::routes::users::handlers::get_me,
        crate::routes::users::handlers::update_me,
        crate::routes::users::handlers::list_users,
        crate::routes::users::handlers::get_user_by_id,
        crate::routes::users::handlers::admin_create_user,
        crate::routes::users::handlers::delete_user,
    ),
    components(schemas(
        RegisterRequest,
        LoginRequest,
        RefreshRequest,
        LogoutRequest,
        VerifyEmailRequest,
        ForgotPasswordRequest,
        ResetPasswordRequest,
        UpdateMeRequest,
        AdminCreateUserRequest,
        PublicUserDto,
        AuthResponseDto,
        OkFlagDto,
        HealthStatus
    )),
    modifiers(&SecurityAddon)
)]
pub struct ApiDoc;

#[must_use]
pub fn document() -> utoipa::openapi::OpenApi {
    ApiDoc::openapi()
}

pub fn router() -> Router<AppState> {
    Router::new().merge(Scalar::with_url("/docs", document()))
}
