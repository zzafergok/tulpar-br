use std::fmt;
use std::sync::Arc;

use axum::extract::FromRef;
use metrics_exporter_prometheus::PrometheusHandle;
use tulpar_application::audit::service::AuditService;
use tulpar_application::auth::service::AuthService;
use tulpar_application::error::PortError;
use tulpar_application::ports::cache::CacheStore;
use tulpar_application::ports::idempotency::IdempotencyStore;
use tulpar_application::ports::token_service::TokenService;
use tulpar_application::ports::unit_of_work::UnitOfWork;
use tulpar_application::user::service::UserService;
use tulpar_shared::config::Settings;

#[async_trait::async_trait]
pub trait HealthProber: Send + Sync {
    async fn ping_redis(&self) -> Result<(), PortError>;
}

#[derive(Clone)]
pub struct AppState {
    pub settings: Arc<Settings>,
    pub auth_service: Arc<AuthService>,
    pub user_service: Arc<UserService>,
    pub audit_service: Arc<AuditService>,
    pub token_service: Arc<dyn TokenService>,
    pub idempotency: Arc<dyn IdempotencyStore>,
    pub cache: Arc<dyn CacheStore>,
    pub uow: Arc<dyn UnitOfWork>,
    pub health_prober: Arc<dyn HealthProber>,
    pub metrics_handle: Option<PrometheusHandle>,
}

impl fmt::Debug for AppState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AppState")
            .field("app_name", &self.settings.app.name)
            .finish_non_exhaustive()
    }
}

impl FromRef<AppState> for Arc<Settings> {
    fn from_ref(state: &AppState) -> Self {
        Arc::clone(&state.settings)
    }
}

impl FromRef<AppState> for Arc<AuthService> {
    fn from_ref(state: &AppState) -> Self {
        Arc::clone(&state.auth_service)
    }
}

impl FromRef<AppState> for Arc<UserService> {
    fn from_ref(state: &AppState) -> Self {
        Arc::clone(&state.user_service)
    }
}

impl FromRef<AppState> for Arc<dyn TokenService> {
    fn from_ref(state: &AppState) -> Self {
        Arc::clone(&state.token_service)
    }
}
