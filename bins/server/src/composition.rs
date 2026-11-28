use std::sync::Arc;

use secrecy::ExposeSecret as _;
use sqlx::PgPool;
use tulpar_api::state::{AppState, HealthProber};
use tulpar_application::audit::service::AuditService;
use tulpar_application::auth::service::AuthService;
use tulpar_application::error::PortError;
use tulpar_application::ports::job_queue::JobQueue;
use tulpar_application::ports::token_service::TokenService;
use tulpar_application::user::service::UserService;
use tulpar_infrastructure::cache::redis::RedisCacheStore;
use tulpar_infrastructure::clock::SystemClock;
use tulpar_infrastructure::persistence::audit_repo::PgAuditRepository;
use tulpar_infrastructure::persistence::idempotency_repo::PgIdempotencyStore;
use tulpar_infrastructure::persistence::session_repo::PgSessionRepository;
use tulpar_infrastructure::persistence::tx::PgUnitOfWork;
use tulpar_infrastructure::persistence::user_repo::PgUserRepository;
use tulpar_infrastructure::queue::apalis::ApalisJobQueue;
use tulpar_infrastructure::security::argon2_hasher::Argon2Hasher;
use tulpar_infrastructure::security::jwt::JwtTokenService;
use tulpar_shared::config::Settings;

struct RedisHealthProber {
    redis: RedisCacheStore,
}

#[async_trait::async_trait]
impl HealthProber for RedisHealthProber {
    async fn ping_redis(&self) -> Result<(), PortError> {
        self.redis.ping().await
    }
}

pub async fn build_state(settings: Settings, pool: PgPool) -> anyhow::Result<AppState> {
    let settings_arc = Arc::new(settings);
    let user_repo = Arc::new(PgUserRepository::new(pool.clone()));
    let session_repo = Arc::new(PgSessionRepository::new(pool.clone()));
    let audit_repo = Arc::new(PgAuditRepository::new(pool.clone()));
    let idempotency = Arc::new(PgIdempotencyStore::new(pool.clone()));
    let uow = Arc::new(PgUnitOfWork::new(pool));

    let hasher = Arc::new(Argon2Hasher);
    let token_service: Arc<dyn TokenService> =
        Arc::new(JwtTokenService::try_new(&settings_arc.jwt)?);
    let clock = Arc::new(SystemClock);

    let redis_cache = RedisCacheStore::connect(&settings_arc.redis)?;
    let job_queue: Arc<dyn JobQueue> =
        Arc::new(ApalisJobQueue::connect(settings_arc.redis.url.expose_secret()).await?);

    let auth_service = Arc::new(AuthService::new(
        user_repo.clone(),
        session_repo,
        hasher.clone(),
        token_service.clone(),
        job_queue,
        uow.clone(),
        clock.clone(),
        settings_arc.jwt.refresh_ttl_secs,
    ));

    let user_service = Arc::new(UserService::new(user_repo, hasher, uow.clone(), clock));
    let audit_service = Arc::new(AuditService::new(audit_repo));
    let metrics_handle = if settings_arc.app.expose_metrics {
        Some(tulpar_shared::metrics::init_metrics()?)
    } else {
        None
    };

    Ok(AppState {
        settings: settings_arc,
        auth_service,
        user_service,
        audit_service,
        token_service,
        idempotency,
        cache: Arc::new(redis_cache.clone()),
        uow,
        health_prober: Arc::new(RedisHealthProber { redis: redis_cache }),
        metrics_handle,
    })
}
