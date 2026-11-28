use thiserror::Error;

#[derive(Debug, Error)]
pub enum DomainError {
    #[error("invalid email address")]
    InvalidEmail,
    #[error("password must be between 8 and 128 characters")]
    WeakPassword,
    #[error("display name must be between 2 and 50 characters")]
    InvalidDisplayName,
    #[error("invalid role value: {0}")]
    InvalidRole(String),
    #[error("invalid credentials")]
    InvalidCredentials,
    #[error("refresh token reuse detected")]
    TokenReuseDetected,
    #[error("session has expired or been revoked")]
    SessionInvalid,
}

#[derive(Debug, Error)]
pub enum RepoError {
    #[error("unique constraint violation")]
    Conflict(Option<String>),
    #[error("foreign key violation")]
    ForeignKey,
    #[error("record not found")]
    NotFound,
    #[error("invalid stored data: {0}")]
    CorruptData(String),
    #[error("unexpected persistence error: {0}")]
    Unexpected(String),
}
