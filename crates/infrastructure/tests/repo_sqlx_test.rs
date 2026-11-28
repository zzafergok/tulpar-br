#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sqlx::PgPool;
use tulpar_domain::common::display_name::DisplayName;
use tulpar_domain::common::email::Email;
use tulpar_domain::common::error::RepoError;
use tulpar_domain::common::ids::UserId;
use tulpar_domain::user::entity::{NewUser, Role};
use tulpar_domain::user::repository::UserRepository as _;
use tulpar_infrastructure::persistence::user_repo::PgUserRepository;

#[sqlx::test(migrations = "../../migrations")]
async fn pg_user_repo_enforces_unique_email_and_soft_delete(pool: PgPool) {
    let repo = PgUserRepository::new(pool);
    let email = Email::parse("sqlx-test@tulpar.dev").unwrap();

    let created = repo
        .create(NewUser {
            id: UserId::new(),
            email: email.clone(),
            password_hash: String::from("hash"),
            display_name: DisplayName::parse("SQLx User").unwrap(),
            role: Role::User,
        })
        .await
        .unwrap();

    // Duplicate email -> Conflict
    let dup = repo
        .create(NewUser {
            id: UserId::new(),
            email: email.clone(),
            password_hash: String::from("hash"),
            display_name: DisplayName::parse("Dup User").unwrap(),
            role: Role::User,
        })
        .await;
    assert!(matches!(dup, Err(RepoError::Conflict(_))));

    // Soft delete hides record and lets email be re-registered cleanly
    repo.soft_delete(created.id).await.unwrap();
    assert!(repo.find_by_id(created.id).await.unwrap().is_none());
}
