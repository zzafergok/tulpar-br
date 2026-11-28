use sqlx::{Executor, Postgres};
use tulpar_domain::auth::repository::SessionRepository;
use tulpar_domain::auth::session::{NewSession, Session};
use tulpar_domain::common::error::RepoError;
use tulpar_domain::common::ids::{SessionFamilyId, SessionId, UserId};

use crate::persistence::error::map_sqlx_error;
use crate::persistence::rows::SessionRow;

pub async fn insert_session<'e, E>(executor: E, session: NewSession) -> Result<Session, RepoError>
where
    E: Executor<'e, Database = Postgres>,
{
    let row = sqlx::query_as!(
        SessionRow,
        r#"
        INSERT INTO sessions (id, user_id, family_id, refresh_token_hash, user_agent, expires_at)
        VALUES ($1, $2, $3, $4, $5, $6)
        RETURNING id, user_id, family_id, refresh_token_hash, user_agent, expires_at, revoked_at, created_at
        "#,
        session.id.as_uuid(),
        session.user_id.as_uuid(),
        session.family_id.as_uuid(),
        session.refresh_token_hash,
        session.user_agent,
        session.expires_at
    )
    .fetch_one(executor)
    .await
    .map_err(map_sqlx_error)?;

    Ok(Session::from(row))
}

pub async fn revoke_session_by_id<'e, E>(executor: E, id: SessionId) -> Result<(), RepoError>
where
    E: Executor<'e, Database = Postgres>,
{
    sqlx::query!(
        r#"UPDATE sessions SET revoked_at = COALESCE(revoked_at, NOW()) WHERE id = $1"#,
        id.as_uuid()
    )
    .execute(executor)
    .await
    .map_err(map_sqlx_error)?;
    Ok(())
}

pub async fn revoke_sessions_for_user<'e, E>(executor: E, user_id: UserId) -> Result<(), RepoError>
where
    E: Executor<'e, Database = Postgres>,
{
    sqlx::query!(
        r#"UPDATE sessions SET revoked_at = COALESCE(revoked_at, NOW()) WHERE user_id = $1"#,
        user_id.as_uuid()
    )
    .execute(executor)
    .await
    .map_err(map_sqlx_error)?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct PgSessionRepository {
    pool: sqlx::PgPool,
}

impl PgSessionRepository {
    #[must_use]
    pub const fn new(pool: sqlx::PgPool) -> Self {
        Self { pool }
    }

    pub async fn cleanup_expired(&self) -> Result<u64, RepoError> {
        let res = sqlx::query!(
            r#"
            DELETE FROM sessions
            WHERE expires_at < NOW()
               OR (revoked_at IS NOT NULL AND revoked_at < NOW() - INTERVAL '7 days')
            "#
        )
        .execute(&self.pool)
        .await
        .map_err(map_sqlx_error)?;
        Ok(res.rows_affected())
    }
}

#[async_trait::async_trait]
impl SessionRepository for PgSessionRepository {
    async fn create(&self, session: NewSession) -> Result<Session, RepoError> {
        insert_session(&self.pool, session).await
    }

    async fn find_by_token_hash(&self, token_hash: &str) -> Result<Option<Session>, RepoError> {
        let row = sqlx::query_as!(
            SessionRow,
            r#"
            SELECT id, user_id, family_id, refresh_token_hash, user_agent, expires_at, revoked_at, created_at
            FROM sessions
            WHERE refresh_token_hash = $1
            "#,
            token_hash
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        Ok(row.map(Session::from))
    }

    async fn revoke_by_id(&self, id: SessionId) -> Result<(), RepoError> {
        revoke_session_by_id(&self.pool, id).await
    }

    async fn revoke_family(&self, family_id: SessionFamilyId) -> Result<(), RepoError> {
        sqlx::query!(
            r#"UPDATE sessions SET revoked_at = COALESCE(revoked_at, NOW()) WHERE family_id = $1"#,
            family_id.as_uuid()
        )
        .execute(&self.pool)
        .await
        .map_err(map_sqlx_error)?;
        Ok(())
    }

    async fn revoke_all_for_user(&self, user_id: UserId) -> Result<(), RepoError> {
        revoke_sessions_for_user(&self.pool, user_id).await
    }
}
