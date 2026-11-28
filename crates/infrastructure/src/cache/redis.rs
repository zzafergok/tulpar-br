use std::fmt;

use deadpool_redis::redis::AsyncCommands as _;
use deadpool_redis::{Config, Pool, Runtime};
use secrecy::ExposeSecret as _;
use tulpar_application::error::PortError;
use tulpar_application::ports::cache::CacheStore;
use tulpar_shared::config::RedisSettings;

#[derive(Clone)]
pub struct RedisCacheStore {
    pool: Pool,
}

impl fmt::Debug for RedisCacheStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RedisCacheStore").finish_non_exhaustive()
    }
}

impl RedisCacheStore {
    pub fn connect(settings: &RedisSettings) -> anyhow::Result<Self> {
        let cfg = Config::from_url(settings.url.expose_secret());
        let pool = cfg.create_pool(Some(Runtime::Tokio1))?;
        Ok(Self { pool })
    }

    #[must_use]
    pub fn pool(&self) -> &Pool {
        &self.pool
    }

    pub async fn ping(&self) -> Result<(), PortError> {
        let mut conn = self
            .pool
            .get()
            .await
            .map_err(|e| PortError::Cache(e.to_string()))?;
        deadpool_redis::redis::cmd("PING")
            .query_async::<String>(&mut *conn)
            .await
            .map_err(|e| PortError::Cache(e.to_string()))?;
        Ok(())
    }
}

#[async_trait::async_trait]
impl CacheStore for RedisCacheStore {
    async fn get(&self, key: &str) -> Result<Option<String>, PortError> {
        let mut conn = self
            .pool
            .get()
            .await
            .map_err(|e| PortError::Cache(e.to_string()))?;
        conn.get(key)
            .await
            .map_err(|e| PortError::Cache(e.to_string()))
    }

    async fn set(&self, key: &str, value: &str, ttl_secs: u64) -> Result<(), PortError> {
        let mut conn = self
            .pool
            .get()
            .await
            .map_err(|e| PortError::Cache(e.to_string()))?;
        conn.set_ex::<_, _, ()>(key, value, ttl_secs)
            .await
            .map_err(|e| PortError::Cache(e.to_string()))
    }

    async fn del(&self, key: &str) -> Result<(), PortError> {
        let mut conn = self
            .pool
            .get()
            .await
            .map_err(|e| PortError::Cache(e.to_string()))?;
        conn.del::<_, ()>(key)
            .await
            .map_err(|e| PortError::Cache(e.to_string()))
    }
}
