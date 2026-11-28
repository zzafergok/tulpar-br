#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode, header};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt as _;
use tulpar_api::state::{AppState, HealthProber};
use tulpar_application::audit::service::AuditService;
use tulpar_application::auth::service::AuthService;
use tulpar_application::error::PortError;
use tulpar_application::ports::token_service::TokenService;
use tulpar_application::user::service::UserService;
use tulpar_infrastructure::clock::SystemClock;
use tulpar_infrastructure::persistence::audit_repo::PgAuditRepository;
use tulpar_infrastructure::persistence::idempotency_repo::PgIdempotencyStore;
use tulpar_infrastructure::persistence::session_repo::PgSessionRepository;
use tulpar_infrastructure::persistence::tx::PgUnitOfWork;
use tulpar_infrastructure::persistence::user_repo::PgUserRepository;
use tulpar_infrastructure::security::argon2_hasher::Argon2Hasher;
use tulpar_infrastructure::security::jwt::JwtTokenService;
use tulpar_test_utils::app::test_settings;
use tulpar_test_utils::fakes::InMemoryRepos;

struct DummyProber;

#[async_trait::async_trait]
impl HealthProber for DummyProber {
    async fn ping_redis(&self) -> Result<(), PortError> {
        Ok(())
    }
}

async fn read_json(res: axum::response::Response) -> Value {
    let bytes = to_bytes(res.into_body(), 1024 * 1024).await.unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

#[sqlx::test(migrations = "../../migrations")]
async fn full_e2e_auth_flow_against_postgres(pool: PgPool) {
    let settings = Arc::new(test_settings());
    let users_repo = Arc::new(PgUserRepository::new(pool.clone()));
    let sessions_repo = Arc::new(PgSessionRepository::new(pool.clone()));
    let audits_repo = Arc::new(PgAuditRepository::new(pool.clone()));
    let idempotency = Arc::new(PgIdempotencyStore::new(pool.clone()));
    let uow = Arc::new(PgUnitOfWork::new(pool));
    let hasher = Arc::new(Argon2Hasher);
    let tokens: Arc<dyn TokenService> = Arc::new(JwtTokenService::try_new(&settings.jwt).unwrap());
    let clock = Arc::new(SystemClock);
    let memory = Arc::new(InMemoryRepos::default());

    let auth_service = Arc::new(AuthService::new(
        users_repo.clone(),
        sessions_repo,
        hasher.clone(),
        tokens.clone(),
        memory.clone(),
        uow.clone(),
        clock.clone(),
        settings.jwt.refresh_ttl_secs,
    ));
    let user_service = Arc::new(UserService::new(users_repo, hasher, uow.clone(), clock));
    let audit_service = Arc::new(AuditService::new(audits_repo));

    let app = tulpar_api::router::build(AppState {
        settings,
        auth_service,
        user_service,
        audit_service,
        token_service: tokens,
        idempotency,
        cache: memory,
        uow,
        health_prober: Arc::new(DummyProber),
        metrics_handle: None,
    });

    // 1. Register
    let reg = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/register")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "email": "e2e@tulpar.dev",
                        "password": "Password123!",
                        "display_name": "E2E User"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(reg.status(), StatusCode::CREATED);

    // 2. Login
    let login = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "email": "e2e@tulpar.dev",
                        "password": "Password123!"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(login.status(), StatusCode::OK);
    let login_json = read_json(login).await;
    let refresh_1 = login_json["data"]["refresh_token"]
        .as_str()
        .unwrap()
        .to_owned();

    // 3. Refresh -> rotates refresh_1 into refresh_2
    let refresh_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/refresh")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "refresh_token": refresh_1 }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(refresh_res.status(), StatusCode::OK);
    let refresh_json = read_json(refresh_res).await;
    let refresh_2 = refresh_json["data"]["refresh_token"]
        .as_str()
        .unwrap()
        .to_owned();

    // 4. Reuse old refresh_1 -> 401 and family revoked
    let reuse = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/refresh")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "refresh_token": refresh_1 }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(reuse.status(), StatusCode::UNAUTHORIZED);

    // 5. Logout with refresh_2
    let logout = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/logout")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "refresh_token": refresh_2 }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(logout.status(), StatusCode::OK);
}

#[test]
#[ignore = "requires Docker daemon for testcontainers"]
fn docker_testcontainers_smoke_reference() {
    let _ = std::any::type_name::<testcontainers::core::WaitFor>();
}
