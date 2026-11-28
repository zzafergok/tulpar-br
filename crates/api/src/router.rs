use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderValue, Method, Response, StatusCode};
use axum::middleware::from_fn;
use serde_json::json;
use tower::ServiceBuilder;
use tower_http::catch_panic::CatchPanicLayer;
use tower_http::compression::CompressionLayer;
use tower_http::cors::{Any, CorsLayer};
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer};
use tower_http::timeout::TimeoutLayer;
use tower_http::trace::TraceLayer;

use crate::middleware::rate_limit::apply_rate_limit;
use crate::middleware::request_context::{X_REQUEST_ID, inject_error_request_id};
use crate::openapi;
use crate::routes;
use crate::state::AppState;

fn panic_to_500(_err: Box<dyn std::any::Any + Send + 'static>) -> Response<Body> {
    let payload = json!({
        "success": false,
        "error": {
            "code": "INTERNAL_ERROR",
            "message": "Unexpected internal error",
            "details": null
        }
    });
    let mut res = Response::new(Body::from(payload.to_string()));
    *res.status_mut() = StatusCode::INTERNAL_SERVER_ERROR;
    res.headers_mut().insert(
        axum::http::header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    res
}

fn cors_layer(origins: &[String]) -> CorsLayer {
    let base = CorsLayer::new()
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers(Any);

    if origins.iter().any(|o| o.trim() == "*") {
        return base.allow_origin(Any);
    }

    let parsed: Vec<HeaderValue> = origins
        .iter()
        .filter_map(|origin| origin.parse::<HeaderValue>().ok())
        .collect();

    if parsed.is_empty() {
        base.allow_origin(Any)
    } else {
        base.allow_origin(parsed)
    }
}

pub fn build(state: AppState) -> Router {
    let v1 = Router::new()
        .nest("/auth", routes::auth::router(state.clone()))
        .nest("/users", routes::users::router(state.clone()));

    let mut router = Router::new()
        .nest("/api/v1", v1)
        .merge(routes::health::router());

    if state.settings.app.enable_openapi {
        router = router.merge(openapi::router());
    }

    let built = router
        .layer(from_fn(inject_error_request_id))
        .layer(
            ServiceBuilder::new()
                .layer(SetRequestIdLayer::new(
                    X_REQUEST_ID.clone(),
                    MakeRequestUuid,
                ))
                .layer(TraceLayer::new_for_http())
                .layer(PropagateRequestIdLayer::new(X_REQUEST_ID.clone()))
                .layer(CatchPanicLayer::custom(panic_to_500))
                .layer(TimeoutLayer::with_status_code(
                    StatusCode::REQUEST_TIMEOUT,
                    Duration::from_secs(state.settings.app.request_timeout_secs),
                ))
                .layer(RequestBodyLimitLayer::new(
                    state.settings.app.body_limit_bytes,
                ))
                .layer(CompressionLayer::new())
                .layer(cors_layer(&state.settings.app.cors_origins)),
        )
        .with_state(state);

    apply_rate_limit(built, 50, 100)
}
