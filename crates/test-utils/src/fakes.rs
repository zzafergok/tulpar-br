use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use secrecy::ExposeSecret as _;
use time::OffsetDateTime;
use tulpar_api::state::HealthProber;
use tulpar_application::error::{AppServiceError, PortError};
use tulpar_application::ports::cache::CacheStore;
use tulpar_application::ports::clock::Clock;
use tulpar_application::ports::idempotency::{CachedIdempotentResponse, IdempotencyStore};
use tulpar_application::ports::job_queue::{BackgroundJob, JobQueue};
use tulpar_application::ports::mailer::{MailMessage, Mailer};
use tulpar_application::ports::outbox::{NewOutboxEvent, OutboxEvent, OutboxRepository};
use tulpar_application::ports::password_hasher::PasswordHasher;
use tulpar_application::ports::unit_of_work::{TransactionRepos, UnitOfWork};
use tulpar_domain::audit::entity::{AuditLog, NewAuditLog};
use tulpar_domain::audit::repository::AuditRepository;
use tulpar_domain::auth::repository::SessionRepository;
use tulpar_domain::auth::session::{NewSession, Session};
use tulpar_domain::common::display_name::DisplayName;
use tulpar_domain::common::email::Email;
use tulpar_domain::common::error::RepoError;
use tulpar_domain::common::ids::{OutboxEventId, SessionFamilyId, SessionId, UserId};
use tulpar_domain::common::pagination::{Cursor, Page};
use tulpar_domain::user::entity::{NewUser, User};
use tulpar_domain::user::repository::UserRepository;

#[derive(Debug, Default)]
pub struct InMemoryStore {
    pub users: HashMap<UserId, (User, bool)>,
    pub sessions: HashMap<SessionId, Session>,
    pub audits: Vec<AuditLog>,
    pub outbox: Vec<OutboxEvent>,
    pub cache: HashMap<String, String>,
    pub idempotency: HashMap<String, CachedIdempotentResponse>,
    pub mails: Vec<MailMessage>,
    pub jobs: Vec<BackgroundJob>,
}

#[derive(Debug, Clone, Default)]
pub struct InMemoryRepos {
    pub store: Arc<Mutex<InMemoryStore>>,
}

#[async_trait::async_trait]
impl UserRepository for InMemoryRepos {
    async fn find_by_id(&self, id: UserId) -> Result<Option<User>, RepoError> {
        let g = self.store.lock().unwrap();
        Ok(g.users
            .get(&id)
            .filter(|(_, del)| !del)
            .map(|(u, _)| u.clone()))
    }

    async fn find_by_email(&self, email: &Email) -> Result<Option<User>, RepoError> {
        let g = self.store.lock().unwrap();
        Ok(g.users
            .values()
            .find(|(u, del)| !del && u.email == *email)
            .map(|(u, _)| u.clone()))
    }

    async fn list(&self, cursor: Cursor) -> Result<Page<User>, RepoError> {
        let g = self.store.lock().unwrap();
        let mut active: Vec<User> = g
            .users
            .values()
            .filter(|(_, del)| !del)
            .map(|(u, _)| u.clone())
            .collect();
        active.sort_by_key(|a| std::cmp::Reverse(a.id));
        let filtered: Vec<User> = match cursor.after_id {
            Some(after) => active
                .into_iter()
                .filter(|u| u.id.as_uuid() < after)
                .collect(),
            None => active,
        };
        let limit = usize::try_from(cursor.limit.clamp(1, 100)).unwrap_or(20);
        let has_more = filtered.len() > limit;
        let items: Vec<User> = filtered.into_iter().take(limit).collect();
        let next_cursor = if has_more {
            items.last().map(|u| u.id.as_uuid())
        } else {
            None
        };
        Ok(Page {
            items,
            next_cursor,
            has_more,
        })
    }

    async fn create(&self, user: NewUser) -> Result<User, RepoError> {
        let mut g = self.store.lock().unwrap();
        if g.users
            .values()
            .any(|(u, del)| !del && u.email == user.email)
        {
            return Err(RepoError::Conflict(Some(String::from(
                "idx_users_email_active",
            ))));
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
        let mut g = self.store.lock().unwrap();
        let (u, del) = g.users.get_mut(&id).ok_or(RepoError::NotFound)?;
        if *del {
            return Err(RepoError::NotFound);
        }
        u.display_name = display_name;
        u.updated_at = OffsetDateTime::now_utc();
        Ok(u.clone())
    }

    async fn update_password_hash(
        &self,
        id: UserId,
        password_hash: String,
    ) -> Result<(), RepoError> {
        let mut g = self.store.lock().unwrap();
        let (u, del) = g.users.get_mut(&id).ok_or(RepoError::NotFound)?;
        if *del {
            return Err(RepoError::NotFound);
        }
        u.password_hash = password_hash;
        Ok(())
    }

    async fn mark_email_verified(&self, id: UserId) -> Result<(), RepoError> {
        let mut g = self.store.lock().unwrap();
        let (u, del) = g.users.get_mut(&id).ok_or(RepoError::NotFound)?;
        if *del {
            return Err(RepoError::NotFound);
        }
        u.email_verified = true;
        Ok(())
    }

    async fn soft_delete(&self, id: UserId) -> Result<(), RepoError> {
        let mut g = self.store.lock().unwrap();
        let (_, del) = g.users.get_mut(&id).ok_or(RepoError::NotFound)?;
        if *del {
            return Err(RepoError::NotFound);
        }
        *del = true;
        Ok(())
    }
}

#[async_trait::async_trait]
impl SessionRepository for InMemoryRepos {
    async fn create(&self, session: NewSession) -> Result<Session, RepoError> {
        let mut g = self.store.lock().unwrap();
        let s = Session {
            id: session.id,
            user_id: session.user_id,
            family_id: session.family_id,
            refresh_token_hash: session.refresh_token_hash,
            user_agent: session.user_agent,
            expires_at: session.expires_at,
            revoked_at: None,
            created_at: OffsetDateTime::now_utc(),
        };
        g.sessions.insert(s.id, s.clone());
        Ok(s)
    }

    async fn find_by_token_hash(&self, token_hash: &str) -> Result<Option<Session>, RepoError> {
        let g = self.store.lock().unwrap();
        Ok(g.sessions
            .values()
            .find(|s| s.refresh_token_hash == token_hash)
            .cloned())
    }

    async fn revoke_by_id(&self, id: SessionId) -> Result<(), RepoError> {
        let mut g = self.store.lock().unwrap();
        if let Some(s) = g.sessions.get_mut(&id) {
            s.revoked_at.get_or_insert_with(OffsetDateTime::now_utc);
        }
        Ok(())
    }

    async fn revoke_family(&self, family_id: SessionFamilyId) -> Result<(), RepoError> {
        let mut g = self.store.lock().unwrap();
        let now = OffsetDateTime::now_utc();
        for s in g.sessions.values_mut().filter(|s| s.family_id == family_id) {
            s.revoked_at.get_or_insert(now);
        }
        Ok(())
    }

    async fn revoke_all_for_user(&self, user_id: UserId) -> Result<(), RepoError> {
        let mut g = self.store.lock().unwrap();
        let now = OffsetDateTime::now_utc();
        for s in g.sessions.values_mut().filter(|s| s.user_id == user_id) {
            s.revoked_at.get_or_insert(now);
        }
        Ok(())
    }
}

#[async_trait::async_trait]
impl AuditRepository for InMemoryRepos {
    async fn record(&self, entry: NewAuditLog) -> Result<(), RepoError> {
        let mut g = self.store.lock().unwrap();
        g.audits.push(AuditLog {
            id: entry.id,
            user_id: entry.user_id,
            action: entry.action,
            entity: entry.entity,
            entity_id: entry.entity_id,
            metadata_json: entry.metadata_json,
            created_at: OffsetDateTime::now_utc(),
        });
        Ok(())
    }

    async fn list_for_user(&self, user_id: UserId, limit: u32) -> Result<Vec<AuditLog>, RepoError> {
        let g = self.store.lock().unwrap();
        Ok(g.audits
            .iter()
            .filter(|a| a.user_id == Some(user_id))
            .take(limit as usize)
            .cloned()
            .collect())
    }
}

#[async_trait::async_trait]
impl OutboxRepository for InMemoryRepos {
    async fn enqueue(&self, event: NewOutboxEvent) -> Result<(), RepoError> {
        let mut g = self.store.lock().unwrap();
        g.outbox.push(OutboxEvent {
            id: event.id,
            event_type: event.event_type,
            payload_json: event.payload_json,
            processed_at: None,
            created_at: OffsetDateTime::now_utc(),
        });
        Ok(())
    }

    async fn fetch_pending(&self, limit: i64) -> Result<Vec<OutboxEvent>, RepoError> {
        let g = self.store.lock().unwrap();
        Ok(g.outbox
            .iter()
            .filter(|o| o.processed_at.is_none())
            .take(usize::try_from(limit.max(0)).unwrap_or(50))
            .cloned()
            .collect())
    }

    async fn mark_processed(&self, id: OutboxEventId) -> Result<(), RepoError> {
        let mut g = self.store.lock().unwrap();
        if let Some(item) = g.outbox.iter_mut().find(|o| o.id == id) {
            item.processed_at = Some(OffsetDateTime::now_utc());
        }
        Ok(())
    }
}

impl TransactionRepos for InMemoryRepos {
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
impl UnitOfWork for InMemoryRepos {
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
impl CacheStore for InMemoryRepos {
    async fn get(&self, key: &str) -> Result<Option<String>, PortError> {
        Ok(self.store.lock().unwrap().cache.get(key).cloned())
    }

    async fn set(&self, key: &str, value: &str, _ttl_secs: u64) -> Result<(), PortError> {
        self.store
            .lock()
            .unwrap()
            .cache
            .insert(key.to_owned(), value.to_owned());
        Ok(())
    }

    async fn del(&self, key: &str) -> Result<(), PortError> {
        self.store.lock().unwrap().cache.remove(key);
        Ok(())
    }
}

#[async_trait::async_trait]
impl IdempotencyStore for InMemoryRepos {
    async fn get(&self, key: &str) -> Result<Option<CachedIdempotentResponse>, PortError> {
        Ok(self.store.lock().unwrap().idempotency.get(key).cloned())
    }

    async fn put(
        &self,
        key: &str,
        record: &CachedIdempotentResponse,
        _ttl_secs: u64,
    ) -> Result<(), PortError> {
        self.store
            .lock()
            .unwrap()
            .idempotency
            .insert(key.to_owned(), record.clone());
        Ok(())
    }
}

#[async_trait::async_trait]
impl Mailer for InMemoryRepos {
    async fn send(&self, message: MailMessage) -> Result<(), PortError> {
        self.store.lock().unwrap().mails.push(message);
        Ok(())
    }
}

#[async_trait::async_trait]
impl JobQueue for InMemoryRepos {
    async fn enqueue(&self, job: BackgroundJob) -> Result<(), PortError> {
        self.store.lock().unwrap().jobs.push(job);
        Ok(())
    }
}

#[derive(Debug, Clone, Default)]
pub struct TestHasher;

#[async_trait::async_trait]
impl PasswordHasher for TestHasher {
    async fn hash(&self, password: secrecy::SecretString) -> Result<String, PortError> {
        Ok(format!("test-hash:{}", password.expose_secret()))
    }

    async fn verify(
        &self,
        password: secrecy::SecretString,
        hash: String,
    ) -> Result<bool, PortError> {
        Ok(hash == format!("test-hash:{}", password.expose_secret()))
    }

    async fn verify_dummy(&self, _password: secrecy::SecretString) -> Result<(), PortError> {
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct FixedClock(pub OffsetDateTime);

impl Default for FixedClock {
    fn default() -> Self {
        Self(OffsetDateTime::now_utc())
    }
}

impl Clock for FixedClock {
    fn now(&self) -> OffsetDateTime {
        self.0
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct OkHealthProber;

#[async_trait::async_trait]
impl HealthProber for OkHealthProber {
    async fn ping_redis(&self) -> Result<(), PortError> {
        Ok(())
    }
}
