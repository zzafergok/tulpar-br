use crate::audit::entity::{AuditLog, NewAuditLog};
use crate::common::error::RepoError;
use crate::common::ids::UserId;

#[async_trait::async_trait]
pub trait AuditRepository: Send + Sync {
    async fn record(&self, entry: NewAuditLog) -> Result<(), RepoError>;
    async fn list_for_user(&self, user_id: UserId, limit: u32) -> Result<Vec<AuditLog>, RepoError>;
}
