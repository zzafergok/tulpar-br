use sqlx::{Executor, Postgres};
use tulpar_application::ports::outbox::{NewOutboxEvent, OutboxEvent, OutboxRepository};
use tulpar_domain::common::error::RepoError;
use tulpar_domain::common::ids::OutboxEventId;

use crate::persistence::error::map_sqlx_error;
use crate::persistence::rows::OutboxRow;

pub async fn insert_outbox<'e, E>(executor: E, event: NewOutboxEvent) -> Result<(), RepoError>
where
    E: Executor<'e, Database = Postgres>,
{
    sqlx::query!(
        r#"
        INSERT INTO outbox_events (id, event_type, payload_json)
        VALUES ($1, $2, $3)
        "#,
        event.id.as_uuid(),
        event.event_type,
        event.payload_json
    )
    .execute(executor)
    .await
    .map_err(map_sqlx_error)?;

    Ok(())
}

#[derive(Debug, Clone)]
pub struct PgOutboxRepository {
    pool: sqlx::PgPool,
}

impl PgOutboxRepository {
    #[must_use]
    pub const fn new(pool: sqlx::PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait::async_trait]
impl OutboxRepository for PgOutboxRepository {
    async fn enqueue(&self, event: NewOutboxEvent) -> Result<(), RepoError> {
        insert_outbox(&self.pool, event).await
    }

    async fn fetch_pending(&self, limit: i64) -> Result<Vec<OutboxEvent>, RepoError> {
        let rows = sqlx::query_as!(
            OutboxRow,
            r#"
            SELECT id, event_type, payload_json, processed_at, created_at
            FROM outbox_events
            WHERE processed_at IS NULL
            ORDER BY created_at ASC
            LIMIT $1
            "#,
            limit.clamp(1, 200)
        )
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        Ok(rows.into_iter().map(OutboxEvent::from).collect())
    }

    async fn mark_processed(&self, id: OutboxEventId) -> Result<(), RepoError> {
        sqlx::query!(
            r#"UPDATE outbox_events SET processed_at = NOW() WHERE id = $1"#,
            id.as_uuid()
        )
        .execute(&self.pool)
        .await
        .map_err(map_sqlx_error)?;
        Ok(())
    }
}
