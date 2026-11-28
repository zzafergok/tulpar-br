use sqlx::{Executor, Postgres};
use tulpar_domain::audit::entity::{AuditLog, NewAuditLog};
use tulpar_domain::audit::repository::AuditRepository;
use tulpar_domain::common::error::RepoError;
use tulpar_domain::common::ids::UserId;

use crate::persistence::error::map_sqlx_error;
use crate::persistence::rows::AuditLogRow;

pub async fn insert_audit_log<'e, E>(executor: E, entry: NewAuditLog) -> Result<(), RepoError>
where
    E: Executor<'e, Database = Postgres>,
{
    sqlx::query!(
        r#"
        INSERT INTO audit_logs (id, user_id, action, entity, entity_id, metadata_json)
        VALUES ($1, $2, $3, $4, $5, $6)
        "#,
        entry.id.as_uuid(),
        entry.user_id.map(|u| u.as_uuid()),
        entry.action,
        entry.entity,
        entry.entity_id,
        entry.metadata_json
    )
    .execute(executor)
    .await
    .map_err(map_sqlx_error)?;

    Ok(())
}

#[derive(Debug, Clone)]
pub struct PgAuditRepository {
    pool: sqlx::PgPool,
}

impl PgAuditRepository {
    #[must_use]
    pub const fn new(pool: sqlx::PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait::async_trait]
impl AuditRepository for PgAuditRepository {
    async fn record(&self, entry: NewAuditLog) -> Result<(), RepoError> {
        insert_audit_log(&self.pool, entry).await
    }

    async fn list_for_user(&self, user_id: UserId, limit: u32) -> Result<Vec<AuditLog>, RepoError> {
        let rows = sqlx::query_as!(
            AuditLogRow,
            r#"
            SELECT id, user_id, action, entity, entity_id, metadata_json, created_at
            FROM audit_logs
            WHERE user_id = $1
            ORDER BY created_at DESC
            LIMIT $2
            "#,
            user_id.as_uuid(),
            i64::from(limit.clamp(1, 100))
        )
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        Ok(rows.into_iter().map(AuditLog::from).collect())
    }
}
