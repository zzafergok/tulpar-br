use std::fmt;
use std::sync::Arc;

use tulpar_domain::audit::entity::NewAuditLog;
use tulpar_domain::common::display_name::DisplayName;
use tulpar_domain::common::email::Email;
use tulpar_domain::common::ids::{AuditLogId, OutboxEventId, UserId};
use tulpar_domain::common::pagination::Page;
use tulpar_domain::common::password::RawPassword;
use tulpar_domain::user::entity::{NewUser, User};
use tulpar_domain::user::events::{UserCreated, UserDeleted};
use tulpar_domain::user::repository::UserRepository;

use crate::error::AppServiceError;
use crate::ports::clock::Clock;
use crate::ports::outbox::NewOutboxEvent;
use crate::ports::password_hasher::PasswordHasher;
use crate::ports::unit_of_work::{UnitOfWork, run_in_tx};
use crate::user::commands::{CreateUserCmd, UpdateProfileCmd};
use crate::user::queries::{GetUserQuery, ListUsersQuery};

#[derive(Clone)]
pub struct UserService {
    users: Arc<dyn UserRepository>,
    hasher: Arc<dyn PasswordHasher>,
    uow: Arc<dyn UnitOfWork>,
    clock: Arc<dyn Clock>,
}

impl fmt::Debug for UserService {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UserService").finish_non_exhaustive()
    }
}

impl UserService {
    #[must_use]
    pub fn new(
        users: Arc<dyn UserRepository>,
        hasher: Arc<dyn PasswordHasher>,
        uow: Arc<dyn UnitOfWork>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            users,
            hasher,
            uow,
            clock,
        }
    }

    pub async fn get_by_id(&self, query: GetUserQuery) -> Result<User, AppServiceError> {
        self.users
            .find_by_id(query.user_id)
            .await?
            .ok_or(AppServiceError::NotFound("user"))
    }

    pub async fn list(&self, query: ListUsersQuery) -> Result<Page<User>, AppServiceError> {
        Ok(self.users.list(query.cursor).await?)
    }

    pub async fn admin_create(&self, cmd: CreateUserCmd) -> Result<User, AppServiceError> {
        let email = Email::parse(&cmd.email)?;
        let raw_pw = RawPassword::parse(secrecy::ExposeSecret::expose_secret(&cmd.password))?;
        let display_name = DisplayName::parse(&cmd.display_name)?;
        drop(raw_pw);

        let password_hash = self.hasher.hash(cmd.password).await?;
        let now = self.clock.now();
        let new_user = NewUser {
            id: UserId::new(),
            email: email.clone(),
            password_hash,
            display_name,
            role: cmd.role,
        };

        run_in_tx(&self.uow, move |repos| {
            Box::pin(async move {
                let user = repos.users().create(new_user).await?;
                let evt = UserCreated {
                    user_id: user.id,
                    email: user.email.clone(),
                    occurred_at: now,
                };
                repos
                    .outbox()
                    .enqueue(NewOutboxEvent {
                        id: OutboxEventId::new(),
                        event_type: String::from("user.created"),
                        payload_json: serde_json::to_string(&evt)
                            .map_err(|e| AppServiceError::Internal(e.to_string()))?,
                    })
                    .await?;
                repos
                    .audits()
                    .record(NewAuditLog {
                        id: AuditLogId::new(),
                        user_id: Some(user.id),
                        action: String::from("user.admin_create"),
                        entity: String::from("user"),
                        entity_id: user.id.to_string(),
                        metadata_json: String::from("{}"),
                    })
                    .await?;
                Ok(user)
            })
        })
        .await
    }

    pub async fn update_profile(&self, cmd: UpdateProfileCmd) -> Result<User, AppServiceError> {
        let display_name = DisplayName::parse(&cmd.display_name)?;
        Ok(self.users.update_profile(cmd.user_id, display_name).await?)
    }

    pub async fn soft_delete(
        &self,
        actor_id: UserId,
        target_id: UserId,
    ) -> Result<(), AppServiceError> {
        let now = self.clock.now();
        run_in_tx(&self.uow, move |repos| {
            Box::pin(async move {
                repos.users().soft_delete(target_id).await?;
                repos.sessions().revoke_all_for_user(target_id).await?;
                let evt = UserDeleted {
                    user_id: target_id,
                    occurred_at: now,
                };
                repos
                    .outbox()
                    .enqueue(NewOutboxEvent {
                        id: OutboxEventId::new(),
                        event_type: String::from("user.deleted"),
                        payload_json: serde_json::to_string(&evt)
                            .map_err(|e| AppServiceError::Internal(e.to_string()))?,
                    })
                    .await?;
                repos
                    .audits()
                    .record(NewAuditLog {
                        id: AuditLogId::new(),
                        user_id: Some(actor_id),
                        action: String::from("user.delete"),
                        entity: String::from("user"),
                        entity_id: target_id.to_string(),
                        metadata_json: String::from("{}"),
                    })
                    .await?;
                Ok(())
            })
        })
        .await
    }
}
