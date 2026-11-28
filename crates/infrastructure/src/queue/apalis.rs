use std::fmt;

use apalis::prelude::TaskSink as _;
use apalis_redis::RedisStorage;
use tulpar_application::error::PortError;
use tulpar_application::ports::job_queue::{BackgroundJob, JobQueue};

#[derive(Clone)]
pub struct ApalisJobQueue {
    storage: RedisStorage<BackgroundJob>,
}

impl fmt::Debug for ApalisJobQueue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ApalisJobQueue").finish_non_exhaustive()
    }
}

impl ApalisJobQueue {
    pub async fn connect(redis_url: &str) -> anyhow::Result<Self> {
        let conn = apalis_redis::connect(redis_url).await?;
        let storage = RedisStorage::new(conn);
        Ok(Self { storage })
    }

    #[must_use]
    pub fn into_storage(self) -> RedisStorage<BackgroundJob> {
        self.storage
    }

    #[must_use]
    pub fn storage_clone(&self) -> RedisStorage<BackgroundJob> {
        self.storage.clone()
    }
}

#[async_trait::async_trait]
impl JobQueue for ApalisJobQueue {
    async fn enqueue(&self, job: BackgroundJob) -> Result<(), PortError> {
        let mut storage = self.storage.clone();
        storage
            .push(job)
            .await
            .map_err(|e| PortError::Queue(e.to_string()))?;
        Ok(())
    }
}
