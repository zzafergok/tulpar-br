use serde::Deserialize;
use tulpar_domain::common::pagination::Cursor;
use uuid::Uuid;
use validator::Validate;

#[derive(Debug, Deserialize, Validate)]
pub struct PaginationQuery {
    pub after_id: Option<Uuid>,
    #[validate(range(min = 1, max = 100))]
    pub limit: Option<u32>,
}

impl From<PaginationQuery> for Cursor {
    fn from(q: PaginationQuery) -> Self {
        Self::clamped(q.after_id, q.limit.unwrap_or(20))
    }
}
