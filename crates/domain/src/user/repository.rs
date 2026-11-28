use crate::common::error::RepoError;
use crate::common::ids::UserId;
use crate::common::pagination::{Cursor, Page};
use crate::common::{display_name::DisplayName, email::Email};
use crate::user::entity::{NewUser, User};

#[async_trait::async_trait]
pub trait UserRepository: Send + Sync {
    async fn find_by_id(&self, id: UserId) -> Result<Option<User>, RepoError>;
    async fn find_by_email(&self, email: &Email) -> Result<Option<User>, RepoError>;
    async fn list(&self, cursor: Cursor) -> Result<Page<User>, RepoError>;
    async fn create(&self, user: NewUser) -> Result<User, RepoError>;
    async fn update_profile(
        &self,
        id: UserId,
        display_name: DisplayName,
    ) -> Result<User, RepoError>;
    async fn update_password_hash(
        &self,
        id: UserId,
        password_hash: String,
    ) -> Result<(), RepoError>;
    async fn mark_email_verified(&self, id: UserId) -> Result<(), RepoError>;
    async fn soft_delete(&self, id: UserId) -> Result<(), RepoError>;
}
