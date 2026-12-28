use crate::ids::PlayerId;
use serde::{Deserialize, Serialize};

/// The five Coup court roles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Duke,
    Assassin,
    Captain,
    Ambassador,
    Contessa,
}

impl Role {
    pub const ALL: [Role; 5] = [
        Role::Duke,
        Role::Assassin,
        Role::Captain,
        Role::Ambassador,
        Role::Contessa,
    ];
}

/// A declared Coup action.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionKind {
    Income,
    ForeignAid,
    Coup,
    Tax,
    Assassinate,
    Steal,
    Exchange,
}

impl ActionKind {
    /// Role claimed by this action, if the action is a character claim.
    pub fn claimed_role(self) -> Option<Role> {
        match self {
            Self::Tax => Some(Role::Duke),
            Self::Assassinate => Some(Role::Assassin),
            Self::Steal => Some(Role::Captain),
            Self::Exchange => Some(Role::Ambassador),
            Self::Income | Self::ForeignAid | Self::Coup => None,
        }
    }

    pub fn is_tax(self) -> bool {
        matches!(self, Self::Tax)
    }

    pub fn removes_influence(self) -> bool {
        matches!(self, Self::Coup | Self::Assassinate)
    }
}

/// Whether a character claim came from an action or a block.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClaimKind {
    Action,
    Block,
}

/// Why a player turned an influence card face-up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InfluenceLossReason {
    Coup,
    Assassinate,
    FailedChallenge,
    LostChallenge,
}

/// Public seating data at the start of a game.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seat {
    pub id: PlayerId,
    pub name: String,
    pub coins: u32,
    pub influence: u8,
}

/// Hidden starting hand. Present only on the authoritative log.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DealtHand {
    pub player: PlayerId,
    pub roles: Vec<Role>,
}

/// Who currently occupies the table, reconstructed from public facts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerSnapshot {
    pub id: PlayerId,
    pub name: String,
    pub coins: u32,
    pub influence: u8,
    pub eliminated: bool,
}

impl PlayerSnapshot {
    /// Lexicographic Coup standing: remaining influence dominates coins.
    pub fn standing_score(&self) -> i64 {
        i64::from(self.influence) * 1_000 + i64::from(self.coins)
    }
}
