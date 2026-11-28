use sqlx::{Executor, Postgres};
use tulpar_domain::common::display_name::DisplayName;
use tulpar_domain::common::email::Email;
use tulpar_domain::common::error::RepoError;
use tulpar_domain::common::ids::UserId;
use tulpar_domain::common::pagination::{Cursor, Page};
use tulpar_domain::user::entity::{NewUser, User};
use tulpar_domain::user::repository::UserRepository;

use crate::persistence::error::map_sqlx_error;
use crate::persistence::rows::UserRow;

pub async fn insert_user<'e, E>(executor: E, user: NewUser) -> Result<User, RepoError>
where
    E: Executor<'e, Database = Postgres>,
{
    let row = sqlx::query_as!(
        UserRow,
        r#"
        INSERT INTO users (id, email, password_hash, display_name, role)
        VALUES ($1, $2, $3, $4, $5)
        RETURNING id, email, password_hash, display_name, role, email_verified, created_at, updated_at
        "#,
        user.id.as_uuid(),
        user.email.as_str(),
        user.password_hash,
        user.display_name.as_str(),
        user.role.as_str()
    )
    .fetch_one(executor)
    .await
    .map_err(map_sqlx_error)?;

    User::try_from(row)
}

pub async fn soft_delete_user<'e, E>(executor: E, id: UserId) -> Result<(), RepoError>
where
    E: Executor<'e, Database = Postgres>,
{
    let res = sqlx::query!(
        r#"
        UPDATE users
        SET deleted_at = NOW(), updated_at = NOW()
        WHERE id = $1 AND deleted_at IS NULL
        "#,
        id.as_uuid()
    )
    .execute(executor)
    .await
    .map_err(map_sqlx_error)?;

    if res.rows_affected() == 0 {
        return Err(RepoError::NotFound);
    }
    Ok(())
}

pub async fn update_user_password<'e, E>(
    executor: E,
    id: UserId,
    password_hash: &str,
) -> Result<(), RepoError>
where
    E: Executor<'e, Database = Postgres>,
{
    let res = sqlx::query!(
        r#"
        UPDATE users
        SET password_hash = $2, updated_at = NOW()
        WHERE id = $1 AND deleted_at IS NULL
        "#,
        id.as_uuid(),
        password_hash
    )
    .execute(executor)
    .await
    .map_err(map_sqlx_error)?;

    if res.rows_affected() == 0 {
        return Err(RepoError::NotFound);
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct PgUserRepository {
    pool: sqlx::PgPool,
}

impl PgUserRepository {
    #[must_use]
    pub const fn new(pool: sqlx::PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait::async_trait]
impl UserRepository for PgUserRepository {
    async fn find_by_id(&self, id: UserId) -> Result<Option<User>, RepoError> {
        let row = sqlx::query_as!(
            UserRow,
            r#"
            SELECT id, email, password_hash, display_name, role, email_verified, created_at, updated_at
            FROM users
            WHERE id = $1 AND deleted_at IS NULL
            "#,
            id.as_uuid()
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        row.map(User::try_from).transpose()
    }

    async fn find_by_email(&self, email: &Email) -> Result<Option<User>, RepoError> {
        let row = sqlx::query_as!(
            UserRow,
            r#"
            SELECT id, email, password_hash, display_name, role, email_verified, created_at, updated_at
            FROM users
            WHERE email = $1 AND deleted_at IS NULL
            "#,
            email.as_str()
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        row.map(User::try_from).transpose()
    }

    async fn list(&self, cursor: Cursor) -> Result<Page<User>, RepoError> {
        let limit_plus_one = i64::from(cursor.limit.clamp(1, 100)) + 1;
        let rows = match cursor.after_id {
            Some(after_id) => {
                sqlx::query_as!(
                    UserRow,
                    r#"
                    SELECT id, email, password_hash, display_name, role, email_verified, created_at, updated_at
                    FROM users
                    WHERE deleted_at IS NULL AND id < $1
                    ORDER BY id DESC
                    LIMIT $2
                    "#,
                    after_id,
                    limit_plus_one
                )
                .fetch_all(&self.pool)
                .await
                .map_err(map_sqlx_error)?
            }
            None => {
                sqlx::query_as!(
                    UserRow,
                    r#"
                    SELECT id, email, password_hash, display_name, role, email_verified, created_at, updated_at
                    FROM users
                    WHERE deleted_at IS NULL
                    ORDER BY id DESC
                    LIMIT $1
                    "#,
                    limit_plus_one
                )
                .fetch_all(&self.pool)
                .await
                .map_err(map_sqlx_error)?
            }
        };

        let page_size = usize::try_from(cursor.limit.clamp(1, 100)).unwrap_or(20);
        let has_more = rows.len() > page_size;
        let mut items = Vec::with_capacity(page_size.min(rows.len()));
        for row in rows.into_iter().take(page_size) {
            items.push(User::try_from(row)?);
        }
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
        insert_user(&self.pool, user).await
    }

    async fn update_profile(
        &self,
        id: UserId,
        display_name: DisplayName,
    ) -> Result<User, RepoError> {
        let row = sqlx::query_as!(
            UserRow,
            r#"
            UPDATE users
            SET display_name = $2, updated_at = NOW()
            WHERE id = $1 AND deleted_at IS NULL
            RETURNING id, email, password_hash, display_name, role, email_verified, created_at, updated_at
            "#,
            id.as_uuid(),
            display_name.as_str()
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(map_sqlx_error)?
        .ok_or(RepoError::NotFound)?;

        User::try_from(row)
    }

    async fn update_password_hash(
        &self,
        id: UserId,
        password_hash: String,
    ) -> Result<(), RepoError> {
        update_user_password(&self.pool, id, &password_hash).await
    }

    async fn mark_email_verified(&self, id: UserId) -> Result<(), RepoError> {
        let res = sqlx::query!(
            r#"
            UPDATE users
            SET email_verified = TRUE, updated_at = NOW()
            WHERE id = $1 AND deleted_at IS NULL
            "#,
            id.as_uuid()
        )
        .execute(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        if res.rows_affected() == 0 {
            return Err(RepoError::NotFound);
        }
        Ok(())
    }

    async fn soft_delete(&self, id: UserId) -> Result<(), RepoError> {
        soft_delete_user(&self.pool, id).await
    }
}
