use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use tokio::sync::Mutex;
use tulpar_application::error::AppServiceError;
use tulpar_application::ports::outbox::{NewOutboxEvent, OutboxEvent, OutboxRepository};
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

use crate::persistence::audit_repo::insert_audit_log;
use crate::persistence::error::map_sqlx_error;
use crate::persistence::outbox_repo::insert_outbox;
use crate::persistence::session_repo::{
    insert_session, revoke_session_by_id, revoke_sessions_for_user,
};
use crate::persistence::user_repo::{insert_user, soft_delete_user, update_user_password};

#[derive(Debug, Clone)]
pub struct PgUnitOfWork {
    pool: sqlx::PgPool,
}

impl PgUnitOfWork {
    #[must_use]
    pub const fn new(pool: sqlx::PgPool) -> Self {
        Self { pool }
    }
}

struct TxScopedRepos {
    tx: Arc<Mutex<Option<sqlx::Transaction<'static, sqlx::Postgres>>>>,
}

impl TxScopedRepos {
    fn users_tx(&self) -> TxUserRepo {
        TxUserRepo {
            tx: Arc::clone(&self.tx),
        }
    }
}

struct TxHandleRepos {
    users: TxUserRepo,
    sessions: TxSessionRepo,
    audits: TxAuditRepo,
    outbox: TxOutboxRepo,
}

impl TransactionRepos for TxHandleRepos {
    fn users(&self) -> &dyn UserRepository {
        &self.users
    }

    fn sessions(&self) -> &dyn SessionRepository {
        &self.sessions
    }

    fn audits(&self) -> &dyn AuditRepository {
        &self.audits
    }

    fn outbox(&self) -> &dyn OutboxRepository {
        &self.outbox
    }
}

struct TxUserRepo {
    tx: Arc<Mutex<Option<sqlx::Transaction<'static, sqlx::Postgres>>>>,
}

struct TxSessionRepo {
    tx: Arc<Mutex<Option<sqlx::Transaction<'static, sqlx::Postgres>>>>,
}

struct TxAuditRepo {
    tx: Arc<Mutex<Option<sqlx::Transaction<'static, sqlx::Postgres>>>>,
}

struct TxOutboxRepo {
    tx: Arc<Mutex<Option<sqlx::Transaction<'static, sqlx::Postgres>>>>,
}

fn missing_tx() -> RepoError {
    RepoError::Unexpected(String::from("transaction already completed"))
}

#[async_trait::async_trait]
impl UserRepository for TxUserRepo {
    async fn find_by_id(&self, _id: UserId) -> Result<Option<User>, RepoError> {
        Err(RepoError::Unexpected(String::from("unused inside tx")))
    }

    async fn find_by_email(&self, _email: &Email) -> Result<Option<User>, RepoError> {
        Err(RepoError::Unexpected(String::from("unused inside tx")))
    }

    async fn list(&self, _cursor: Cursor) -> Result<Page<User>, RepoError> {
        Err(RepoError::Unexpected(String::from("unused inside tx")))
    }

    async fn create(&self, user: NewUser) -> Result<User, RepoError> {
        let mut guard = self.tx.lock().await;
        let tx = guard.as_mut().ok_or_else(missing_tx)?;
        insert_user(&mut **tx, user).await
    }

    async fn update_profile(
        &self,
        _id: UserId,
        _display_name: DisplayName,
    ) -> Result<User, RepoError> {
        Err(RepoError::Unexpected(String::from("unused inside tx")))
    }

    async fn update_password_hash(
        &self,
        id: UserId,
        password_hash: String,
    ) -> Result<(), RepoError> {
        let mut guard = self.tx.lock().await;
        let tx = guard.as_mut().ok_or_else(missing_tx)?;
        update_user_password(&mut **tx, id, &password_hash).await
    }

    async fn mark_email_verified(&self, _id: UserId) -> Result<(), RepoError> {
        Err(RepoError::Unexpected(String::from("unused inside tx")))
    }

    async fn soft_delete(&self, id: UserId) -> Result<(), RepoError> {
        let mut guard = self.tx.lock().await;
        let tx = guard.as_mut().ok_or_else(missing_tx)?;
        soft_delete_user(&mut **tx, id).await
    }
}

#[async_trait::async_trait]
impl SessionRepository for TxSessionRepo {
    async fn create(&self, session: NewSession) -> Result<Session, RepoError> {
        let mut guard = self.tx.lock().await;
        let tx = guard.as_mut().ok_or_else(missing_tx)?;
        insert_session(&mut **tx, session).await
    }

    async fn find_by_token_hash(&self, _token_hash: &str) -> Result<Option<Session>, RepoError> {
        Err(RepoError::Unexpected(String::from("unused inside tx")))
    }

    async fn revoke_by_id(&self, id: SessionId) -> Result<(), RepoError> {
        let mut guard = self.tx.lock().await;
        let tx = guard.as_mut().ok_or_else(missing_tx)?;
        revoke_session_by_id(&mut **tx, id).await
    }

    async fn revoke_family(&self, _family_id: SessionFamilyId) -> Result<(), RepoError> {
        Err(RepoError::Unexpected(String::from("unused inside tx")))
    }

    async fn revoke_all_for_user(&self, user_id: UserId) -> Result<(), RepoError> {
        let mut guard = self.tx.lock().await;
        let tx = guard.as_mut().ok_or_else(missing_tx)?;
        revoke_sessions_for_user(&mut **tx, user_id).await
    }
}

#[async_trait::async_trait]
impl AuditRepository for TxAuditRepo {
    async fn record(&self, entry: NewAuditLog) -> Result<(), RepoError> {
        let mut guard = self.tx.lock().await;
        let tx = guard.as_mut().ok_or_else(missing_tx)?;
        insert_audit_log(&mut **tx, entry).await
    }

    async fn list_for_user(
        &self,
        _user_id: UserId,
        _limit: u32,
    ) -> Result<Vec<AuditLog>, RepoError> {
        Err(RepoError::Unexpected(String::from("unused inside tx")))
    }
}

#[async_trait::async_trait]
impl OutboxRepository for TxOutboxRepo {
    async fn enqueue(&self, event: NewOutboxEvent) -> Result<(), RepoError> {
        let mut guard = self.tx.lock().await;
        let tx = guard.as_mut().ok_or_else(missing_tx)?;
        insert_outbox(&mut **tx, event).await
    }

    async fn fetch_pending(&self, _limit: i64) -> Result<Vec<OutboxEvent>, RepoError> {
        Err(RepoError::Unexpected(String::from("unused inside tx")))
    }

    async fn mark_processed(&self, _id: OutboxEventId) -> Result<(), RepoError> {
        Err(RepoError::Unexpected(String::from("unused inside tx")))
    }
}

#[async_trait::async_trait]
impl UnitOfWork for PgUnitOfWork {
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
        let tx = self.pool.begin().await.map_err(map_sqlx_error)?;
        let shared = Arc::new(Mutex::new(Some(tx)));
        let scoped = TxScopedRepos {
            tx: Arc::clone(&shared),
        };
        let handles = TxHandleRepos {
            users: scoped.users_tx(),
            sessions: TxSessionRepo {
                tx: Arc::clone(&shared),
            },
            audits: TxAuditRepo {
                tx: Arc::clone(&shared),
            },
            outbox: TxOutboxRepo {
                tx: Arc::clone(&shared),
            },
        };

        let result = f(&handles).await;
        let taken = {
            let mut guard = shared.lock().await;
            guard.take()
        };

        match (result, taken) {
            (Ok(value), Some(tx)) => {
                tx.commit().await.map_err(map_sqlx_error)?;
                Ok(value)
            }
            (Err(err), Some(tx)) => {
                let _ = tx.rollback().await;
                Err(err)
            }
            (other, None) => other,
        }
    }

    async fn ping(&self) -> Result<(), RepoError> {
        sqlx::query!("SELECT 1 AS ok")
            .fetch_one(&self.pool)
            .await
            .map_err(map_sqlx_error)?;
        Ok(())
    }
}
