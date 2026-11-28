pub mod dto;
pub mod handlers;

use axum::Router;
use axum::middleware::{from_fn, from_fn_with_state};
use axum::routing::{delete, get, patch, post};

use crate::middleware::auth::require_auth;
use crate::middleware::require_role::require_admin;
use crate::state::AppState;

pub fn router(state: AppState) -> Router<AppState> {
    let self_routes = Router::new()
        .route("/me", get(handlers::get_me))
        .route("/me", patch(handlers::update_me));

    let admin_routes = Router::new()
        .route("/", get(handlers::list_users))
        .route("/", post(handlers::admin_create_user))
        .route("/{id}", get(handlers::get_user_by_id))
        .route("/{id}", delete(handlers::delete_user))
        .route_layer(from_fn(require_admin));

    self_routes
        .merge(admin_routes)
        .route_layer(from_fn_with_state(state, require_auth))
}
