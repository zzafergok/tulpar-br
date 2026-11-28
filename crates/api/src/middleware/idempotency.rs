use axum::body::{Body, to_bytes};
use axum::extract::{Request, State};
use axum::http::Method;
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::Response;
use sha2::{Digest as _, Sha256};
use tulpar_application::ports::idempotency::CachedIdempotentResponse;

use crate::error::ApiError;
use crate::state::AppState;

pub async fn enforce_idempotency(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Result<Response, ApiError> {
    if req.method() != Method::POST {
        return Ok(next.run(req).await);
    }

    let Some(raw_key) = req
        .headers()
        .get("idempotency-key")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|k| !k.is_empty())
        .map(str::to_owned)
    else {
        return Ok(next.run(req).await);
    };

    let path = req.uri().path().to_owned();
    let scoped_key = format!("{path}:{raw_key}");
    let (parts, body) = req.into_parts();
    let body_bytes = to_bytes(body, state.settings.app.body_limit_bytes)
        .await
        .map_err(|_| ApiError::BadRequest(String::from("failed to read request body")))?;

    let req_hash = hex::encode(Sha256::digest(&body_bytes));

    if let Ok(Some(cached)) = state.idempotency.get(&scoped_key).await {
        if cached.request_hash != req_hash {
            return Err(ApiError::Conflict(String::from("IDEMPOTENCY_KEY_CONFLICT")));
        }
        let status = StatusCode::from_u16(cached.status_code).unwrap_or(StatusCode::OK);
        let mut response = Response::new(Body::from(cached.body_json));
        *response.status_mut() = status;
        response.headers_mut().insert(
            axum::http::header::CONTENT_TYPE,
            axum::http::HeaderValue::from_static("application/json"),
        );
        return Ok(response);
    }

    let rebuilt = Request::from_parts(parts, Body::from(body_bytes));
    let response = next.run(rebuilt).await;
    if !response.status().is_success() {
        return Ok(response);
    }

    let (res_parts, res_body) = response.into_parts();
    let res_bytes = to_bytes(res_body, 1024 * 1024).await.unwrap_or_default();

    if let Ok(body_json) = std::str::from_utf8(&res_bytes) {
        let record = CachedIdempotentResponse {
            request_hash: req_hash,
            status_code: res_parts.status.as_u16(),
            body_json: body_json.to_owned(),
        };
        let _ = state.idempotency.put(&scoped_key, &record, 86_400).await;
    }

    Ok(Response::from_parts(res_parts, Body::from(res_bytes)))
}
