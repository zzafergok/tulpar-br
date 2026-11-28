#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use secrecy::{ExposeSecret as _, SecretString};
use time::OffsetDateTime;
use tulpar_application::auth::commands::{LoginCmd, RefreshCmd, RegisterCmd, ResetPasswordCmd};
use tulpar_application::auth::service::AuthService;
use tulpar_application::error::{AppServiceError, PortError};
use tulpar_application::ports::clock::Clock;
use tulpar_application::ports::job_queue::{BackgroundJob, JobQueue};
use tulpar_application::ports::outbox::{NewOutboxEvent, OutboxEvent, OutboxRepository};
use tulpar_application::ports::password_hasher::PasswordHasher;
use tulpar_application::ports::token_service::{AccessClaims, OneTimePurpose, TokenService};
use tulpar_application::ports::unit_of_work::{TransactionRepos, UnitOfWork};
use tulpar_application::user::commands::{CreateUserCmd, UpdateProfileCmd};
use tulpar_application::user::queries::{GetUserQuery, ListUsersQuery};
use tulpar_application::user::service::UserService;
use tulpar_domain::audit::entity::{AuditLog, NewAuditLog};
use tulpar_domain::audit::repository::AuditRepository;
use tulpar_domain::auth::repository::SessionRepository;
use tulpar_domain::auth::session::{NewSession, Session};
use tulpar_domain::common::display_name::DisplayName;
use tulpar_domain::common::email::Email;
use tulpar_domain::common::error::{DomainError, RepoError};
use tulpar_domain::common::ids::{OutboxEventId, SessionFamilyId, SessionId, UserId};
use tulpar_domain::common::pagination::{Cursor, Page};
use tulpar_domain::user::entity::{NewUser, Role, User};
use tulpar_domain::user::repository::UserRepository;

#[derive(Default)]
struct FakeDb {
    users: HashMap<UserId, (User, bool)>,
    sessions: HashMap<SessionId, Session>,
    audits: Vec<AuditLog>,
    outbox: Vec<OutboxEvent>,
    jobs: Vec<BackgroundJob>,
}

#[derive(Clone, Default)]
struct FakePorts {
    db: Arc<Mutex<FakeDb>>,
    seq: Arc<std::sync::atomic::AtomicU64>,
}

#[async_trait::async_trait]
impl UserRepository for FakePorts {
    async fn find_by_id(&self, id: UserId) -> Result<Option<User>, RepoError> {
        Ok(self
            .db
            .lock()
            .unwrap()
            .users
            .get(&id)
            .filter(|(_, d)| !d)
            .map(|(u, _)| u.clone()))
    }

    async fn find_by_email(&self, email: &Email) -> Result<Option<User>, RepoError> {
        Ok(self
            .db
            .lock()
            .unwrap()
            .users
            .values()
            .find(|(u, d)| !d && u.email == *email)
            .map(|(u, _)| u.clone()))
    }

    async fn list(&self, cursor: Cursor) -> Result<Page<User>, RepoError> {
        let items: Vec<User> = self
            .db
            .lock()
            .unwrap()
            .users
            .values()
            .filter(|(_, d)| !d)
            .take(cursor.limit as usize)
            .map(|(u, _)| u.clone())
            .collect();
        Ok(Page {
            items,
            next_cursor: None,
            has_more: false,
        })
    }

    async fn create(&self, user: NewUser) -> Result<User, RepoError> {
        let mut g = self.db.lock().unwrap();
        if g.users.values().any(|(u, d)| !d && u.email == user.email) {
            return Err(RepoError::Conflict(Some(String::from("email"))));
        }
        let now = OffsetDateTime::now_utc();
        let created = User {
            id: user.id,
            email: user.email,
            password_hash: user.password_hash,
            display_name: user.display_name,
            role: user.role,
            email_verified: false,
            created_at: now,
            updated_at: now,
        };
        g.users.insert(created.id, (created.clone(), false));
        Ok(created)
    }

    async fn update_profile(
        &self,
        id: UserId,
        display_name: DisplayName,
    ) -> Result<User, RepoError> {
        let mut g = self.db.lock().unwrap();
        let (u, d) = g.users.get_mut(&id).ok_or(RepoError::NotFound)?;
        if *d {
            return Err(RepoError::NotFound);
        }
        u.display_name = display_name;
        Ok(u.clone())
    }

    async fn update_password_hash(
        &self,
        id: UserId,
        password_hash: String,
    ) -> Result<(), RepoError> {
        let mut g = self.db.lock().unwrap();
        let (u, _) = g.users.get_mut(&id).ok_or(RepoError::NotFound)?;
        u.password_hash = password_hash;
        Ok(())
    }

    async fn mark_email_verified(&self, id: UserId) -> Result<(), RepoError> {
        let mut g = self.db.lock().unwrap();
        let (u, _) = g.users.get_mut(&id).ok_or(RepoError::NotFound)?;
        u.email_verified = true;
        Ok(())
    }

    async fn soft_delete(&self, id: UserId) -> Result<(), RepoError> {
        let mut g = self.db.lock().unwrap();
        let (_, d) = g.users.get_mut(&id).ok_or(RepoError::NotFound)?;
        *d = true;
        Ok(())
    }
}

#[async_trait::async_trait]
impl SessionRepository for FakePorts {
    async fn create(&self, s: NewSession) -> Result<Session, RepoError> {
        let row = Session {
            id: s.id,
            user_id: s.user_id,
            family_id: s.family_id,
            refresh_token_hash: s.refresh_token_hash,
            user_agent: s.user_agent,
            expires_at: s.expires_at,
            revoked_at: None,
            created_at: OffsetDateTime::now_utc(),
        };
        self.db.lock().unwrap().sessions.insert(row.id, row.clone());
        Ok(row)
    }

    async fn find_by_token_hash(&self, hash: &str) -> Result<Option<Session>, RepoError> {
        Ok(self
            .db
            .lock()
            .unwrap()
            .sessions
            .values()
            .find(|s| s.refresh_token_hash == hash)
            .cloned())
    }

    async fn revoke_by_id(&self, id: SessionId) -> Result<(), RepoError> {
        if let Some(s) = self.db.lock().unwrap().sessions.get_mut(&id) {
            s.revoked_at = Some(OffsetDateTime::now_utc());
        }
        Ok(())
    }

    async fn revoke_family(&self, family_id: SessionFamilyId) -> Result<(), RepoError> {
        let now = OffsetDateTime::now_utc();
        for s in self
            .db
            .lock()
            .unwrap()
            .sessions
            .values_mut()
            .filter(|s| s.family_id == family_id)
        {
            s.revoked_at = Some(now);
        }
        Ok(())
    }

    async fn revoke_all_for_user(&self, user_id: UserId) -> Result<(), RepoError> {
        let now = OffsetDateTime::now_utc();
        for s in self
            .db
            .lock()
            .unwrap()
            .sessions
            .values_mut()
            .filter(|s| s.user_id == user_id)
        {
            s.revoked_at = Some(now);
        }
        Ok(())
    }
}

#[async_trait::async_trait]
impl AuditRepository for FakePorts {
    async fn record(&self, e: NewAuditLog) -> Result<(), RepoError> {
        self.db.lock().unwrap().audits.push(AuditLog {
            id: e.id,
            user_id: e.user_id,
            action: e.action,
            entity: e.entity,
            entity_id: e.entity_id,
            metadata_json: e.metadata_json,
            created_at: OffsetDateTime::now_utc(),
        });
        Ok(())
    }

    async fn list_for_user(
        &self,
        user_id: UserId,
        _limit: u32,
    ) -> Result<Vec<AuditLog>, RepoError> {
        Ok(self
            .db
            .lock()
            .unwrap()
            .audits
            .iter()
            .filter(|a| a.user_id == Some(user_id))
            .cloned()
            .collect())
    }
}

#[async_trait::async_trait]
impl OutboxRepository for FakePorts {
    async fn enqueue(&self, e: NewOutboxEvent) -> Result<(), RepoError> {
        self.db.lock().unwrap().outbox.push(OutboxEvent {
            id: e.id,
            event_type: e.event_type,
            payload_json: e.payload_json,
            processed_at: None,
            created_at: OffsetDateTime::now_utc(),
        });
        Ok(())
    }

    async fn fetch_pending(&self, _limit: i64) -> Result<Vec<OutboxEvent>, RepoError> {
        Ok(Vec::new())
    }

    async fn mark_processed(&self, _id: OutboxEventId) -> Result<(), RepoError> {
        Ok(())
    }
}

impl TransactionRepos for FakePorts {
    fn users(&self) -> &dyn UserRepository {
        self
    }

    fn sessions(&self) -> &dyn SessionRepository {
        self
    }

    fn audits(&self) -> &dyn AuditRepository {
        self
    }

    fn outbox(&self) -> &dyn OutboxRepository {
        self
    }
}

#[async_trait::async_trait]
impl UnitOfWork for FakePorts {
    async fn run_json(
        &self,
        f: Box<
            dyn for<'a> FnOnce(
                    &'a dyn TransactionRepos,
                ) -> Pin<
                    Box<
                        dyn Future<Output = Result<serde_json::Value, AppServiceError>> + Send + 'a,
                    >,
                > + Send,
        >,
    ) -> Result<serde_json::Value, AppServiceError> {
        f(self).await
    }

    async fn ping(&self) -> Result<(), RepoError> {
        Ok(())
    }
}

#[async_trait::async_trait]
impl JobQueue for FakePorts {
    async fn enqueue(&self, job: BackgroundJob) -> Result<(), PortError> {
        self.db.lock().unwrap().jobs.push(job);
        Ok(())
    }
}

#[async_trait::async_trait]
impl PasswordHasher for FakePorts {
    async fn hash(&self, pw: SecretString) -> Result<String, PortError> {
        Ok(format!("h:{}", pw.expose_secret()))
    }

    async fn verify(&self, pw: SecretString, hash: String) -> Result<bool, PortError> {
        Ok(hash == format!("h:{}", pw.expose_secret()))
    }

    async fn verify_dummy(&self, _pw: SecretString) -> Result<(), PortError> {
        Ok(())
    }
}

impl TokenService for FakePorts {
    fn issue_access_token(&self, user_id: UserId, role: Role) -> Result<(String, u64), PortError> {
        Ok((format!("acc:{user_id}:{role}"), 900))
    }

    fn verify_access_token(&self, token: &str) -> Result<AccessClaims, PortError> {
        let rest = token
            .strip_prefix("acc:")
            .ok_or_else(|| PortError::Token(String::from("bad")))?;
        let (uid, _) = rest
            .split_once(':')
            .ok_or_else(|| PortError::Token(String::from("bad")))?;
        Ok(AccessClaims {
            sub: UserId::from_uuid(uid.parse().unwrap()),
            role: Role::User,
            exp: 9_999_999_999,
            iat: 1,
            iss: String::from("test"),
        })
    }

    fn issue_one_time_token(
        &self,
        user_id: UserId,
        purpose: OneTimePurpose,
    ) -> Result<String, PortError> {
        let tag = match purpose {
            OneTimePurpose::EmailVerify => "verify",
            OneTimePurpose::PasswordReset => "reset",
        };
        Ok(format!("{tag}:{user_id}"))
    }

    fn verify_one_time_token(
        &self,
        token: &str,
        expected: OneTimePurpose,
    ) -> Result<UserId, PortError> {
        let prefix = match expected {
            OneTimePurpose::EmailVerify => "verify:",
            OneTimePurpose::PasswordReset => "reset:",
        };
        let raw = token
            .strip_prefix(prefix)
            .ok_or_else(|| PortError::Token(String::from("wrong purpose")))?;
        Ok(UserId::from_uuid(raw.parse().unwrap()))
    }

    fn generate_refresh_token(&self) -> String {
        let n = self.seq.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        format!("refresh-token-{n}")
    }

    fn hash_refresh_token(&self, token: &str) -> String {
        format!("sha:{token}")
    }

    fn constant_time_eq(&self, a: &str, b: &str) -> bool {
        a == b
    }
}

impl Clock for FakePorts {
    fn now(&self) -> OffsetDateTime {
        OffsetDateTime::now_utc()
    }
}

#[tokio::test]
async fn auth_and_user_services_cover_full_lifecycle() {
    let fakes = Arc::new(FakePorts::default());
    let auth = AuthService::new(
        fakes.clone(),
        fakes.clone(),
        fakes.clone(),
        fakes.clone(),
        fakes.clone(),
        fakes.clone(),
        fakes.clone(),
        3600,
    );
    let users = UserService::new(fakes.clone(), fakes.clone(), fakes.clone(), fakes.clone());

    let reg = auth
        .register(RegisterCmd {
            email: String::from("app@tulpar.dev"),
            password: SecretString::from("Password123!"),
            display_name: String::from("App User"),
            user_agent: None,
        })
        .await
        .unwrap();

    // Verify email & login
    let verify_tok = auth.issue_verification_token(reg.user.id).unwrap();
    auth.verify_email(&verify_tok).await.unwrap();
    let fetched = users
        .get_by_id(GetUserQuery {
            user_id: reg.user.id,
        })
        .await
        .unwrap();
    assert!(fetched.email_verified);

    // Missing email still returns InvalidCredentials (with dummy hash check)
    let missing = auth
        .login(LoginCmd {
            email: String::from("missing@tulpar.dev"),
            password: SecretString::from("Password123!"),
            user_agent: None,
        })
        .await
        .unwrap_err();
    assert!(matches!(
        missing,
        AppServiceError::Domain(DomainError::InvalidCredentials)
    ));

    let logged = auth
        .login(LoginCmd {
            email: String::from("app@tulpar.dev"),
            password: SecretString::from("Password123!"),
            user_agent: None,
        })
        .await
        .unwrap();

    let rotated = auth
        .refresh(RefreshCmd {
            refresh_token: logged.refresh_token.clone(),
            user_agent: None,
        })
        .await
        .unwrap();

    // Reuse detection revokes family
    let reuse = auth
        .refresh(RefreshCmd {
            refresh_token: logged.refresh_token,
            user_agent: None,
        })
        .await
        .unwrap_err();
    assert!(matches!(
        reuse,
        AppServiceError::Domain(DomainError::TokenReuseDetected)
    ));

    let after_revoke = auth
        .refresh(RefreshCmd {
            refresh_token: rotated.refresh_token,
            user_agent: None,
        })
        .await
        .unwrap_err();
    assert!(matches!(
        after_revoke,
        AppServiceError::Domain(DomainError::TokenReuseDetected)
    ));

    // Forgot & reset password + logout
    auth.forgot_password("app@tulpar.dev").await.unwrap();
    auth.reset_password(ResetPasswordCmd {
        token: format!("reset:{}", reg.user.id),
        new_password: SecretString::from("NewPass123!"),
    })
    .await
    .unwrap();
    auth.logout("non-existent").await.unwrap();
    auth.logout_all(reg.user.id).await.unwrap();
}

#[tokio::test]
async fn user_service_crud_and_soft_delete() {
    let fakes = Arc::new(FakePorts::default());
    let users = UserService::new(fakes.clone(), fakes.clone(), fakes.clone(), fakes);

    let created = users
        .admin_create(CreateUserCmd {
            email: String::from("admin2@tulpar.dev"),
            password: SecretString::from("Password123!"),
            display_name: String::from("Admin Two"),
            role: Role::Admin,
        })
        .await
        .unwrap();

    let updated = users
        .update_profile(UpdateProfileCmd {
            user_id: created.id,
            display_name: String::from("Updated Admin"),
        })
        .await
        .unwrap();
    assert_eq!(updated.display_name.as_str(), "Updated Admin");

    let page = users
        .list(ListUsersQuery {
            cursor: Cursor::clamped(None, 20),
        })
        .await
        .unwrap();
    assert_eq!(page.items.len(), 1);

    users.soft_delete(created.id, created.id).await.unwrap();
    assert!(
        users
            .get_by_id(GetUserQuery {
                user_id: created.id
            })
            .await
            .is_err()
    );
}
