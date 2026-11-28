use std::fmt;
use std::sync::Arc;

use tulpar_domain::audit::entity::AuditLog;
use tulpar_domain::audit::repository::AuditRepository;
use tulpar_domain::common::ids::UserId;

use crate::error::AppServiceError;

#[derive(Clone)]
pub struct AuditService {
    audits: Arc<dyn AuditRepository>,
}

impl fmt::Debug for AuditService {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AuditService").finish_non_exhaustive()
    }
}

impl AuditService {
    #[must_use]
    pub fn new(audits: Arc<dyn AuditRepository>) -> Self {
        Self { audits }
    }

    pub async fn list_for_user(
        &self,
        user_id: UserId,
        limit: u32,
    ) -> Result<Vec<AuditLog>, AppServiceError> {
        Ok(self
            .audits
            .list_for_user(user_id, limit.clamp(1, 100))
            .await?)
    }
}
