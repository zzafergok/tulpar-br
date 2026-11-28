use std::sync::Arc;

use axum::Router;
use secrecy::SecretString;
use tulpar_api::state::AppState;
use tulpar_application::audit::service::AuditService;
use tulpar_application::auth::service::AuthService;
use tulpar_application::ports::token_service::TokenService;
use tulpar_application::user::service::UserService;
use tulpar_infrastructure::security::jwt::JwtTokenService;
use tulpar_shared::config::{
    AppSettings, DatabaseSettings, JwtSettings, OtelSettings, RedisSettings, S3Settings, Settings,
    SmtpSettings,
};

use crate::fakes::{FixedClock, InMemoryRepos, OkHealthProber, TestHasher};

#[must_use]
pub fn test_settings() -> Settings {
    Settings {
        app: AppSettings {
            name: String::from("tulpar-br-test"),
            host: String::from("127.0.0.1"),
            port: 0,
            auto_migrate: true,
            enable_openapi: true,
            expose_metrics: false,
            cors_origins: vec![String::from("*")],
            request_timeout_secs: 30,
            body_limit_bytes: 1024 * 1024,
        },
        database: DatabaseSettings {
            url: SecretString::from("postgresql://tulpar:tulpar@127.0.0.1:5432/tulpar_br"),
            max_connections: 5,
            min_connections: 1,
            acquire_timeout_secs: 5,
            idle_timeout_secs: 60,
            statement_timeout_ms: 5000,
        },
        redis: RedisSettings {
            url: SecretString::from("redis://127.0.0.1:6379"),
            max_size: 4,
        },
        jwt: JwtSettings {
            access_secret: SecretString::from("test_access_secret_at_least_32_characters_long"),
            refresh_secret: SecretString::from("test_refresh_secret_at_least_32_characters_long"),
            access_ttl_secs: 900,
            refresh_ttl_secs: 2_592_000,
            issuer: String::from("tulpar-br-test"),
        },
        smtp: SmtpSettings {
            host: String::from("127.0.0.1"),
            port: 1025,
            from: String::from("test@tulpar.dev"),
            enabled: false,
        },
        s3: S3Settings {
            endpoint: String::from("http://127.0.0.1:9000"),
            region: String::from("us-east-1"),
            bucket: String::from("tulpar-br"),
            access_key: SecretString::from("minioadmin"),
            secret_key: SecretString::from("minioadmin"),
            public_base_url: String::from("http://127.0.0.1:9000/tulpar-br"),
        },
        otel: OtelSettings {
            endpoint: String::new(),
            service_name: String::from("tulpar-br-test"),
            json_logs: false,
        },
    }
}

pub fn build_in_memory_router() -> (Router, InMemoryRepos, Arc<dyn TokenService>) {
    let settings = Arc::new(test_settings());
    let repos = InMemoryRepos::default();
    let repo_arc = Arc::new(repos.clone());
    let hasher = Arc::new(TestHasher);
    let tokens: Arc<dyn TokenService> = Arc::new(JwtTokenService::try_new(&settings.jwt).unwrap());
    let clock = Arc::new(FixedClock::default());

    let auth_service = Arc::new(AuthService::new(
        repo_arc.clone(),
        repo_arc.clone(),
        hasher.clone(),
        tokens.clone(),
        repo_arc.clone(),
        repo_arc.clone(),
        clock.clone(),
        settings.jwt.refresh_ttl_secs,
    ));
    let user_service = Arc::new(UserService::new(
        repo_arc.clone(),
        hasher,
        repo_arc.clone(),
        clock,
    ));
    let audit_service = Arc::new(AuditService::new(repo_arc.clone()));

    let state = AppState {
        settings,
        auth_service,
        user_service,
        audit_service,
        token_service: tokens.clone(),
        idempotency: repo_arc.clone(),
        cache: repo_arc.clone(),
        uow: repo_arc,
        health_prober: Arc::new(OkHealthProber),
        metrics_handle: None,
    };

    (tulpar_api::router::build(state), repos, tokens)
}
