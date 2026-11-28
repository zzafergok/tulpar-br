use std::fmt;
use std::sync::Arc;

use secrecy::ExposeSecret as _;
use serde::{Deserialize, Serialize};
use time::Duration;
use tulpar_domain::audit::entity::NewAuditLog;
use tulpar_domain::auth::repository::SessionRepository;
use tulpar_domain::auth::session::NewSession;
use tulpar_domain::common::display_name::DisplayName;
use tulpar_domain::common::email::Email;
use tulpar_domain::common::error::DomainError;
use tulpar_domain::common::ids::{AuditLogId, OutboxEventId, SessionFamilyId, SessionId, UserId};
use tulpar_domain::common::password::RawPassword;
use tulpar_domain::user::entity::{NewUser, Role, User};
use tulpar_domain::user::events::UserCreated;
use tulpar_domain::user::repository::UserRepository;

use crate::auth::commands::{LoginCmd, RefreshCmd, RegisterCmd, ResetPasswordCmd};
use crate::error::AppServiceError;
use crate::ports::clock::Clock;
use crate::ports::job_queue::{BackgroundJob, JobQueue};
use crate::ports::outbox::NewOutboxEvent;
use crate::ports::password_hasher::PasswordHasher;
use crate::ports::token_service::{OneTimePurpose, TokenService};
use crate::ports::unit_of_work::{UnitOfWork, run_in_tx};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthOutput {
    pub user: User,
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in_secs: u64,
}

#[derive(Clone)]
pub struct AuthService {
    users: Arc<dyn UserRepository>,
    sessions: Arc<dyn SessionRepository>,
    hasher: Arc<dyn PasswordHasher>,
    tokens: Arc<dyn TokenService>,
    jobs: Arc<dyn JobQueue>,
    uow: Arc<dyn UnitOfWork>,
    clock: Arc<dyn Clock>,
    refresh_ttl_secs: u64,
}

impl fmt::Debug for AuthService {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AuthService").finish_non_exhaustive()
    }
}

impl AuthService {
    #[must_use]
    pub fn new(
        users: Arc<dyn UserRepository>,
        sessions: Arc<dyn SessionRepository>,
        hasher: Arc<dyn PasswordHasher>,
        tokens: Arc<dyn TokenService>,
        jobs: Arc<dyn JobQueue>,
        uow: Arc<dyn UnitOfWork>,
        clock: Arc<dyn Clock>,
        refresh_ttl_secs: u64,
    ) -> Self {
        Self {
            users,
            sessions,
            hasher,
            tokens,
            jobs,
            uow,
            clock,
            refresh_ttl_secs,
        }
    }

    pub async fn register(&self, cmd: RegisterCmd) -> Result<AuthOutput, AppServiceError> {
        let email = Email::parse(&cmd.email)?;
        let raw_pw = RawPassword::parse(cmd.password.expose_secret())?;
        let display_name = DisplayName::parse(&cmd.display_name)?;
        drop(raw_pw);

        let password_hash = self.hasher.hash(cmd.password).await?;
        let user_id = UserId::new();
        let family_id = SessionFamilyId::new();
        let raw_refresh = self.tokens.generate_refresh_token();
        let refresh_hash = self.tokens.hash_refresh_token(&raw_refresh);
        let now = self.clock.now();
        let expires_at =
            now + Duration::seconds(i64::try_from(self.refresh_ttl_secs).unwrap_or(2_592_000));
        let user_agent = cmd.user_agent;

        let created_user = run_in_tx(&self.uow, move |repos| {
            Box::pin(async move {
                let user = repos
                    .users()
                    .create(NewUser {
                        id: user_id,
                        email: email.clone(),
                        password_hash,
                        display_name,
                        role: Role::User,
                    })
                    .await?;
                repos
                    .sessions()
                    .create(NewSession {
                        id: SessionId::new(),
                        user_id: user.id,
                        family_id,
                        refresh_token_hash: refresh_hash,
                        user_agent,
                        expires_at,
                    })
                    .await?;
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
                        action: String::from("auth.register"),
                        entity: String::from("user"),
                        entity_id: user.id.to_string(),
                        metadata_json: String::from("{}"),
                    })
                    .await?;
                Ok(user)
            })
        })
        .await?;

        let _ = self
            .jobs
            .enqueue(BackgroundJob::SendWelcomeEmail {
                user_id: created_user.id,
                email: created_user.email.to_string(),
                display_name: created_user.display_name.to_string(),
            })
            .await;

        let (access_token, expires_in_secs) = self
            .tokens
            .issue_access_token(created_user.id, created_user.role)?;

        Ok(AuthOutput {
            user: created_user,
            access_token,
            refresh_token: raw_refresh,
            expires_in_secs,
        })
    }

    pub async fn login(&self, cmd: LoginCmd) -> Result<AuthOutput, AppServiceError> {
        let email = Email::parse(&cmd.email)?;
        let Some(user) = self.users.find_by_email(&email).await? else {
            // Timing-attack mitigation: still perform argon2 verify work on missing accounts
            let _ = self.hasher.verify_dummy(cmd.password).await;
            return Err(AppServiceError::Domain(DomainError::InvalidCredentials));
        };

        let valid = self
            .hasher
            .verify(cmd.password, user.password_hash.clone())
            .await?;
        if !valid {
            return Err(AppServiceError::Domain(DomainError::InvalidCredentials));
        }

        let family_id = SessionFamilyId::new();
        let raw_refresh = self.tokens.generate_refresh_token();
        let refresh_hash = self.tokens.hash_refresh_token(&raw_refresh);
        let now = self.clock.now();
        let expires_at =
            now + Duration::seconds(i64::try_from(self.refresh_ttl_secs).unwrap_or(2_592_000));

        self.sessions
            .create(NewSession {
                id: SessionId::new(),
                user_id: user.id,
                family_id,
                refresh_token_hash: refresh_hash,
                user_agent: cmd.user_agent,
                expires_at,
            })
            .await?;

        let (access_token, expires_in_secs) = self.tokens.issue_access_token(user.id, user.role)?;

        Ok(AuthOutput {
            user,
            access_token,
            refresh_token: raw_refresh,
            expires_in_secs,
        })
    }

    pub async fn refresh(&self, cmd: RefreshCmd) -> Result<AuthOutput, AppServiceError> {
        let presented_hash = self.tokens.hash_refresh_token(&cmd.refresh_token);
        let Some(session) = self.sessions.find_by_token_hash(&presented_hash).await? else {
            return Err(AppServiceError::Domain(DomainError::SessionInvalid));
        };

        let now = self.clock.now();
        if session.revoked_at.is_some() {
            // Reuse of a rotated/revoked token revokes the entire token family
            self.sessions.revoke_family(session.family_id).await?;
            return Err(AppServiceError::Domain(DomainError::TokenReuseDetected));
        }
        if !session.is_active(now)
            || !self
                .tokens
                .constant_time_eq(&session.refresh_token_hash, &presented_hash)
        {
            return Err(AppServiceError::Domain(DomainError::SessionInvalid));
        }

        let user = self
            .users
            .find_by_id(session.user_id)
            .await?
            .ok_or(AppServiceError::Domain(DomainError::SessionInvalid))?;

        let next_refresh = self.tokens.generate_refresh_token();
        let next_hash = self.tokens.hash_refresh_token(&next_refresh);
        let expires_at =
            now + Duration::seconds(i64::try_from(self.refresh_ttl_secs).unwrap_or(2_592_000));
        let user_agent = cmd.user_agent;
        let old_id = session.id;
        let family_id = session.family_id;
        let uid = user.id;

        run_in_tx(&self.uow, move |repos| {
            Box::pin(async move {
                repos.sessions().revoke_by_id(old_id).await?;
                repos
                    .sessions()
                    .create(NewSession {
                        id: SessionId::new(),
                        user_id: uid,
                        family_id,
                        refresh_token_hash: next_hash,
                        user_agent,
                        expires_at,
                    })
                    .await?;
                Ok(())
            })
        })
        .await?;

        let (access_token, expires_in_secs) = self.tokens.issue_access_token(user.id, user.role)?;

        Ok(AuthOutput {
            user,
            access_token,
            refresh_token: next_refresh,
            expires_in_secs,
        })
    }

    pub async fn logout(&self, refresh_token: &str) -> Result<(), AppServiceError> {
        let token_hash = self.tokens.hash_refresh_token(refresh_token);
        if let Some(session) = self.sessions.find_by_token_hash(&token_hash).await? {
            self.sessions.revoke_by_id(session.id).await?;
        }
        Ok(())
    }

    pub async fn logout_all(&self, user_id: UserId) -> Result<(), AppServiceError> {
        Ok(self.sessions.revoke_all_for_user(user_id).await?)
    }

    pub fn issue_verification_token(&self, user_id: UserId) -> Result<String, AppServiceError> {
        Ok(self
            .tokens
            .issue_one_time_token(user_id, OneTimePurpose::EmailVerify)?)
    }

    pub async fn verify_email(&self, token: &str) -> Result<(), AppServiceError> {
        let user_id = self
            .tokens
            .verify_one_time_token(token, OneTimePurpose::EmailVerify)?;
        Ok(self.users.mark_email_verified(user_id).await?)
    }

    pub async fn forgot_password(&self, email_raw: &str) -> Result<(), AppServiceError> {
        let email = Email::parse(email_raw)?;
        if let Some(user) = self.users.find_by_email(&email).await? {
            let reset_token = self
                .tokens
                .issue_one_time_token(user.id, OneTimePurpose::PasswordReset)?;
            let _ = self
                .jobs
                .enqueue(BackgroundJob::SendPasswordResetEmail {
                    email: user.email.to_string(),
                    reset_token,
                })
                .await;
        }
        Ok(())
    }

    pub async fn reset_password(&self, cmd: ResetPasswordCmd) -> Result<(), AppServiceError> {
        let raw_pw = RawPassword::parse(cmd.new_password.expose_secret())?;
        drop(raw_pw);

        let user_id = self
            .tokens
            .verify_one_time_token(&cmd.token, OneTimePurpose::PasswordReset)?;
        let password_hash = self.hasher.hash(cmd.new_password).await?;

        run_in_tx(&self.uow, move |repos| {
            Box::pin(async move {
                repos
                    .users()
                    .update_password_hash(user_id, password_hash)
                    .await?;
                repos.sessions().revoke_all_for_user(user_id).await?;
                Ok(())
            })
        })
        .await
    }
}
