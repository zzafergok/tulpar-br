use std::time::Duration;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde::Serialize;
use serde_json::json;
use tokio::time::timeout;
use utoipa::ToSchema;

use crate::response::ApiResponse;
use crate::state::AppState;

#[derive(Debug, Serialize, ToSchema)]
pub struct HealthStatus {
    pub status: &'static str,
    pub database: &'static str,
    pub redis: &'static str,
}

#[utoipa::path(
    get,
    path = "/health/live",
    tag = "Health",
    responses((status = 200, description = "Liveness probe"))
)]
pub async fn live() -> impl IntoResponse {
    ApiResponse::ok(json!({ "status": "ok" }))
}

#[utoipa::path(
    get,
    path = "/health/ready",
    tag = "Health",
    responses(
        (status = 200, description = "All dependencies healthy", body = HealthStatus),
        (status = 503, description = "Dependency unhealthy")
    )
)]
pub async fn ready(State(state): State<AppState>) -> Response {
    let db_ok = matches!(
        timeout(Duration::from_secs(2), state.uow.ping()).await,
        Ok(Ok(()))
    );
    let redis_ok = matches!(
        timeout(Duration::from_secs(2), state.health_prober.ping_redis()).await,
        Ok(Ok(()))
    );

    let payload = HealthStatus {
        status: if db_ok && redis_ok {
            "ready"
        } else {
            "degraded"
        },
        database: if db_ok { "up" } else { "down" },
        redis: if redis_ok { "up" } else { "down" },
    };

    if db_ok && redis_ok {
        ApiResponse::ok(payload).into_response()
    } else {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({ "success": false, "data": payload })),
        )
            .into_response()
    }
}

pub async fn metrics(State(state): State<AppState>) -> Response {
    if !state.settings.app.expose_metrics {
        return StatusCode::NOT_FOUND.into_response();
    }
    match &state.metrics_handle {
        Some(handle) => (StatusCode::OK, handle.render()).into_response(),
        None => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/health/live", get(live))
        .route("/health/ready", get(ready))
        .route("/metrics", get(metrics))
}
