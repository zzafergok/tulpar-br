use time::OffsetDateTime;
use tulpar_application::ports::outbox::OutboxEvent;
use tulpar_domain::audit::entity::AuditLog;
use tulpar_domain::auth::session::Session;
use tulpar_domain::common::display_name::DisplayName;
use tulpar_domain::common::email::Email;
use tulpar_domain::common::error::RepoError;
use tulpar_domain::common::ids::{AuditLogId, OutboxEventId, SessionFamilyId, SessionId, UserId};
use tulpar_domain::user::entity::{Role, User};
use uuid::Uuid;

#[derive(Debug, sqlx::FromRow)]
pub struct UserRow {
    pub id: Uuid,
    pub email: String,
    pub password_hash: String,
    pub display_name: String,
    pub role: String,
    pub email_verified: bool,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}

impl TryFrom<UserRow> for User {
    type Error = RepoError;

    fn try_from(row: UserRow) -> Result<Self, Self::Error> {
        let email = Email::parse(&row.email).map_err(|e| RepoError::CorruptData(e.to_string()))?;
        let display_name = DisplayName::parse(&row.display_name)
            .map_err(|e| RepoError::CorruptData(e.to_string()))?;
        let role =
            Role::try_from(row.role.as_str()).map_err(|e| RepoError::CorruptData(e.to_string()))?;

        Ok(Self {
            id: UserId::from_uuid(row.id),
            email,
            password_hash: row.password_hash,
            display_name,
            role,
            email_verified: row.email_verified,
            created_at: row.created_at,
            updated_at: row.updated_at,
        })
    }
}

#[derive(Debug, sqlx::FromRow)]
pub struct SessionRow {
    pub id: Uuid,
    pub user_id: Uuid,
    pub family_id: Uuid,
    pub refresh_token_hash: String,
    pub user_agent: Option<String>,
    pub expires_at: OffsetDateTime,
    pub revoked_at: Option<OffsetDateTime>,
    pub created_at: OffsetDateTime,
}

impl From<SessionRow> for Session {
    fn from(row: SessionRow) -> Self {
        Self {
            id: SessionId::from_uuid(row.id),
            user_id: UserId::from_uuid(row.user_id),
            family_id: SessionFamilyId::from_uuid(row.family_id),
            refresh_token_hash: row.refresh_token_hash,
            user_agent: row.user_agent,
            expires_at: row.expires_at,
            revoked_at: row.revoked_at,
            created_at: row.created_at,
        }
    }
}

#[derive(Debug, sqlx::FromRow)]
pub struct AuditLogRow {
    pub id: Uuid,
    pub user_id: Option<Uuid>,
    pub action: String,
    pub entity: String,
    pub entity_id: String,
    pub metadata_json: String,
    pub created_at: OffsetDateTime,
}

impl From<AuditLogRow> for AuditLog {
    fn from(row: AuditLogRow) -> Self {
        Self {
            id: AuditLogId::from_uuid(row.id),
            user_id: row.user_id.map(UserId::from_uuid),
            action: row.action,
            entity: row.entity,
            entity_id: row.entity_id,
            metadata_json: row.metadata_json,
            created_at: row.created_at,
        }
    }
}

#[derive(Debug, sqlx::FromRow)]
pub struct OutboxRow {
    pub id: Uuid,
    pub event_type: String,
    pub payload_json: String,
    pub processed_at: Option<OffsetDateTime>,
    pub created_at: OffsetDateTime,
}

impl From<OutboxRow> for OutboxEvent {
    fn from(row: OutboxRow) -> Self {
        Self {
            id: OutboxEventId::from_uuid(row.id),
            event_type: row.event_type,
            payload_json: row.payload_json,
            processed_at: row.processed_at,
            created_at: row.created_at,
        }
    }
}
