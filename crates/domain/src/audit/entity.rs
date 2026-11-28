use time::OffsetDateTime;

use crate::common::ids::{AuditLogId, UserId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditLog {
    pub id: AuditLogId,
    pub user_id: Option<UserId>,
    pub action: String,
    pub entity: String,
    pub entity_id: String,
    pub metadata_json: String,
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewAuditLog {
    pub id: AuditLogId,
    pub user_id: Option<UserId>,
    pub action: String,
    pub entity: String,
    pub entity_id: String,
    pub metadata_json: String,
}
