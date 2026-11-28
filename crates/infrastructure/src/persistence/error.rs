use tulpar_domain::common::error::RepoError;

pub fn map_sqlx_error(err: sqlx::Error) -> RepoError {
    match err {
        sqlx::Error::Database(ref db) if db.is_unique_violation() => {
            RepoError::Conflict(db.constraint().map(str::to_owned))
        }
        sqlx::Error::Database(ref db) if db.is_foreign_key_violation() => RepoError::ForeignKey,
        sqlx::Error::RowNotFound => RepoError::NotFound,
        other => RepoError::Unexpected(other.to_string()),
    }
}
