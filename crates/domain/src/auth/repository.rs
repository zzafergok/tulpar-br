use crate::auth::session::{NewSession, Session};
use crate::common::error::RepoError;
use crate::common::ids::{SessionFamilyId, SessionId, UserId};

#[async_trait::async_trait]
pub trait SessionRepository: Send + Sync {
    async fn create(&self, session: NewSession) -> Result<Session, RepoError>;
    async fn find_by_token_hash(&self, token_hash: &str) -> Result<Option<Session>, RepoError>;
    async fn revoke_by_id(&self, id: SessionId) -> Result<(), RepoError>;
    async fn revoke_family(&self, family_id: SessionFamilyId) -> Result<(), RepoError>;
    async fn revoke_all_for_user(&self, user_id: UserId) -> Result<(), RepoError>;
}
