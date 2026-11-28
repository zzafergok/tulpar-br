use axum::body::{Body, to_bytes};
use axum::extract::Request;
use axum::http::header::HeaderName;
use axum::middleware::Next;
use axum::response::Response;
use serde_json::Value;

pub static X_REQUEST_ID: HeaderName = HeaderName::from_static("x-request-id");

pub async fn inject_error_request_id(req: Request, next: Next) -> Response {
    let request_id = req
        .headers()
        .get(&X_REQUEST_ID)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);

    let res = next.run(req).await;
    if res.status().is_success() {
        return res;
    }

    let Some(req_id) = request_id else {
        return res;
    };

    let (parts, body) = res.into_parts();
    let Ok(bytes) = to_bytes(body, 64 * 1024).await else {
        return Response::from_parts(parts, Body::empty());
    };

    if let Ok(mut val) = serde_json::from_slice::<Value>(&bytes)
        && let Some(obj) = val.as_object_mut()
    {
        obj.entry("requestId")
            .or_insert_with(|| Value::String(req_id));
        if let Ok(new_bytes) = serde_json::to_vec(&val) {
            return Response::from_parts(parts, Body::from(new_bytes));
        }
    }

    Response::from_parts(parts, Body::from(bytes))
}
