use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cursor {
    pub after_id: Option<Uuid>,
    pub limit: u32,
}

impl Cursor {
    #[must_use]
    pub fn clamped(after_id: Option<Uuid>, limit: u32) -> Self {
        Self {
            after_id,
            limit: limit.clamp(1, 100),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub next_cursor: Option<Uuid>,
    pub has_more: bool,
}
