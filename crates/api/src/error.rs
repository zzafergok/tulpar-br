use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};
use tulpar_application::error::AppServiceError;
use tulpar_domain::common::error::DomainError;

#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("bad request: {0}")]
    BadRequest(String),

    #[error("validation failed")]
    Validation(#[from] validator::ValidationErrors),

    #[error("unauthorized")]
    Unauthorized,

    #[error("forbidden")]
    Forbidden,

    #[error("{0} not found")]
    NotFound(&'static str),

    #[error("conflict: {0}")]
    Conflict(String),

    #[error("too many requests")]
    TooManyRequests,

    #[error(transparent)]
    Internal(#[from] anyhow::Error),
}

impl From<DomainError> for ApiError {
    fn from(err: DomainError) -> Self {
        match err {
            DomainError::InvalidEmail
            | DomainError::WeakPassword
            | DomainError::InvalidDisplayName
            | DomainError::InvalidRole(_) => Self::BadRequest(err.to_string()),
            DomainError::InvalidCredentials
            | DomainError::TokenReuseDetected
            | DomainError::SessionInvalid => Self::Unauthorized,
        }
    }
}

impl From<AppServiceError> for ApiError {
    fn from(err: AppServiceError) -> Self {
        match err {
            AppServiceError::Domain(d) => Self::from(d),
            AppServiceError::Conflict(code) => Self::Conflict(code),
            AppServiceError::Unauthorized => Self::Unauthorized,
            AppServiceError::Forbidden => Self::Forbidden,
            AppServiceError::NotFound(entity) => Self::NotFound(entity),
            AppServiceError::Validation(msg) => Self::BadRequest(msg),
            AppServiceError::Internal(msg) => Self::Internal(anyhow::anyhow!(msg)),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code, details): (StatusCode, &str, Option<Value>) = match &self {
            Self::BadRequest(_) => (StatusCode::BAD_REQUEST, "BAD_REQUEST", None),
            Self::Validation(errs) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "VALIDATION_ERROR",
                serde_json::to_value(errs).ok(),
            ),
            Self::Unauthorized => (StatusCode::UNAUTHORIZED, "UNAUTHORIZED", None),
            Self::Forbidden => (StatusCode::FORBIDDEN, "FORBIDDEN", None),
            Self::NotFound(_) => (StatusCode::NOT_FOUND, "NOT_FOUND", None),
            Self::Conflict(conflict_code) => (StatusCode::CONFLICT, conflict_code.as_str(), None),
            Self::TooManyRequests => (StatusCode::TOO_MANY_REQUESTS, "RATE_LIMITED", None),
            Self::Internal(err) => {
                tracing::error!(error = ?err, "internal API error");
                (StatusCode::INTERNAL_SERVER_ERROR, "INTERNAL_ERROR", None)
            }
        };

        let message = if status.is_server_error() {
            String::from("Unexpected internal error")
        } else {
            self.to_string()
        };

        (
            status,
            Json(json!({
                "success": false,
                "error": {
                    "code": code,
                    "message": message,
                    "details": details,
                }
            })),
        )
            .into_response()
    }
}
