use time::OffsetDateTime;
use tulpar_domain::common::error::RepoError;
use tulpar_domain::common::ids::OutboxEventId;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewOutboxEvent {
    pub id: OutboxEventId,
    pub event_type: String,
    pub payload_json: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutboxEvent {
    pub id: OutboxEventId,
    pub event_type: String,
    pub payload_json: String,
    pub processed_at: Option<OffsetDateTime>,
    pub created_at: OffsetDateTime,
}

#[async_trait::async_trait]
pub trait OutboxRepository: Send + Sync {
    async fn enqueue(&self, event: NewOutboxEvent) -> Result<(), RepoError>;
    async fn fetch_pending(&self, limit: i64) -> Result<Vec<OutboxEvent>, RepoError>;
    async fn mark_processed(&self, id: OutboxEventId) -> Result<(), RepoError>;
}
