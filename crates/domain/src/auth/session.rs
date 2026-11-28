use time::OffsetDateTime;

use crate::common::ids::{SessionFamilyId, SessionId, UserId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub id: SessionId,
    pub user_id: UserId,
    pub family_id: SessionFamilyId,
    pub refresh_token_hash: String,
    pub user_agent: Option<String>,
    pub expires_at: OffsetDateTime,
    pub revoked_at: Option<OffsetDateTime>,
    pub created_at: OffsetDateTime,
}

impl Session {
    #[must_use]
    pub fn is_active(&self, now: OffsetDateTime) -> bool {
        self.revoked_at.is_none() && self.expires_at > now
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSession {
    pub id: SessionId,
    pub user_id: UserId,
    pub family_id: SessionFamilyId,
    pub refresh_token_hash: String,
    pub user_agent: Option<String>,
    pub expires_at: OffsetDateTime,
}
