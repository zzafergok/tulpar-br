use tulpar_domain::common::ids::UserId;
use tulpar_domain::common::pagination::Cursor;

#[derive(Debug, Clone, Copy)]
pub struct GetUserQuery {
    pub user_id: UserId,
}

#[derive(Debug, Clone, Copy)]
pub struct ListUsersQuery {
    pub cursor: Cursor,
}
