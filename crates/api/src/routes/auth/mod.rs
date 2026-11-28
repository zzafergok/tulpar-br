pub mod dto;
pub mod handlers;

use axum::Router;
use axum::middleware::from_fn_with_state;
use axum::routing::post;

use crate::middleware::auth::require_auth;
use crate::middleware::idempotency::enforce_idempotency;
use crate::state::AppState;

pub fn router(state: AppState) -> Router<AppState> {
    let public = Router::new()
        .route(
            "/register",
            post(handlers::register)
                .route_layer(from_fn_with_state(state.clone(), enforce_idempotency)),
        )
        .route("/login", post(handlers::login))
        .route("/refresh", post(handlers::refresh))
        .route("/logout", post(handlers::logout))
        .route("/verify-email", post(handlers::verify_email))
        .route("/forgot-password", post(handlers::forgot_password))
        .route("/reset-password", post(handlers::reset_password));

    let protected = Router::new()
        .route("/logout-all", post(handlers::logout_all))
        .route(
            "/verify-email/request",
            post(handlers::request_verification),
        )
        .route_layer(from_fn_with_state(state, require_auth));

    public.merge(protected)
}
