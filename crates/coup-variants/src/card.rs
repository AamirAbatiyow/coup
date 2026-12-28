use crate::ids::CardId;
use crate::role::Role;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Card {
    pub id: CardId,
    pub role: Role,
}

impl Card {
    pub fn new(id: CardId, role: Role) -> Self {
        Self { id, role }
    }
}

pub const COPIES_PER_ROLE: usize = 3;
pub const COURT_SIZE: usize = 15;
