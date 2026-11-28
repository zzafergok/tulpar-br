use serde::{Deserialize, Serialize};
use tulpar_domain::common::ids::UserId;

use crate::error::PortError;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BackgroundJob {
    SendWelcomeEmail {
        user_id: UserId,
        email: String,
        display_name: String,
    },
    SendPasswordResetEmail {
        email: String,
        reset_token: String,
    },
}

#[async_trait::async_trait]
pub trait JobQueue: Send + Sync {
    async fn enqueue(&self, job: BackgroundJob) -> Result<(), PortError>;
}
