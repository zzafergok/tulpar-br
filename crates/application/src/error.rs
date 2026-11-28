use thiserror::Error;
use tulpar_domain::common::error::{DomainError, RepoError};

#[derive(Debug, Error)]
pub enum PortError {
    #[error("password hashing failure")]
    Hashing,
    #[error("token operation failure: {0}")]
    Token(String),
    #[error("cache operation failure: {0}")]
    Cache(String),
    #[error("mail delivery failure: {0}")]
    Mail(String),
    #[error("queue dispatch failure: {0}")]
    Queue(String),
    #[error("storage failure: {0}")]
    Storage(String),
}

#[derive(Debug, Error)]
pub enum AppServiceError {
    #[error(transparent)]
    Domain(#[from] DomainError),

    #[error("conflict: {0}")]
    Conflict(String),

    #[error("unauthorized")]
    Unauthorized,

    #[error("forbidden")]
    Forbidden,

    #[error("{0} not found")]
    NotFound(&'static str),

    #[error("validation error: {0}")]
    Validation(String),

    #[error("unexpected internal failure: {0}")]
    Internal(String),
}

impl From<RepoError> for AppServiceError {
    fn from(err: RepoError) -> Self {
        match err {
            RepoError::Conflict(constraint) => {
                Self::Conflict(constraint.unwrap_or_else(|| String::from("RESOURCE_CONFLICT")))
            }
            RepoError::ForeignKey => Self::Conflict(String::from("FOREIGN_KEY_VIOLATION")),
            RepoError::NotFound => Self::NotFound("resource"),
            RepoError::CorruptData(msg) | RepoError::Unexpected(msg) => Self::Internal(msg),
        }
    }
}

impl From<PortError> for AppServiceError {
    fn from(err: PortError) -> Self {
        match err {
            PortError::Token(_) => Self::Unauthorized,
            other => Self::Internal(other.to_string()),
        }
    }
}
