use serde::{Deserialize, Serialize};
use std::fmt;

use crate::ids::{PlayerId, Role};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Action {
    Income,
    ForeignAid,
    Coup { target: PlayerId },
    Tax,
    Assassinate { target: PlayerId },
    Steal { target: PlayerId },
    Exchange,
}

impl Action {
    pub fn target(self) -> Option<PlayerId> {
        match self {
            Action::Coup { target } | Action::Assassinate { target } | Action::Steal { target } => {
                Some(target)
            }
            Action::Income | Action::ForeignAid | Action::Tax | Action::Exchange => None,
        }
    }

    pub fn claim(self) -> Option<Role> {
        match self {
            Action::Tax => Some(Role::Duke),
            Action::Assassinate { .. } => Some(Role::Assassin),
            Action::Steal { .. } => Some(Role::Captain),
            Action::Exchange => Some(Role::Ambassador),
            Action::Income | Action::ForeignAid | Action::Coup { .. } => None,
        }
    }

    pub fn cost(self) -> u16 {
        match self {
            Action::Coup { .. } => 7,
            Action::Assassinate { .. } => 3,
            _ => 0,
        }
    }

    pub fn needs_target(self) -> bool {
        self.target().is_some()
    }
}

impl fmt::Display for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Action::Income => write!(f, "Income"),
            Action::ForeignAid => write!(f, "Foreign Aid"),
            Action::Coup { target } => write!(f, "Coup {target}"),
            Action::Tax => write!(f, "Tax"),
            Action::Assassinate { target } => write!(f, "Assassinate {target}"),
            Action::Steal { target } => write!(f, "Steal {target}"),
            Action::Exchange => write!(f, "Exchange"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ClaimSource {
    Action,
    Block,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Resume {
    /// Coup or assassination hit. Advance the turn after the loss.
    FinishAction,
    /// Action claim failed. Refund any prepaid cost, then advance.
    CancelAction { refund: u16 },
    /// Challenger lost. The claim stands.
    ClaimStands { source: ClaimSource },
    /// Block claim failed. The original action resolves.
    BlockFailed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PhaseKind {
    Unstarted,
    AwaitAction,
    AwaitChallenge,
    AwaitProve,
    AwaitBlock,
    AwaitLoseInfluence,
    AwaitExchange,
    GameOver,
}

impl fmt::Display for PhaseKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            PhaseKind::Unstarted => "unstarted",
            PhaseKind::AwaitAction => "await-action",
            PhaseKind::AwaitChallenge => "await-challenge",
            PhaseKind::AwaitProve => "await-prove",
            PhaseKind::AwaitBlock => "await-block",
            PhaseKind::AwaitLoseInfluence => "await-lose-influence",
            PhaseKind::AwaitExchange => "await-exchange",
            PhaseKind::GameOver => "game-over",
        };
        f.write_str(name)
    }
}

impl PhaseKind {
    pub fn parse(raw: &str) -> Option<Self> {
        Some(match raw {
            "unstarted" => Self::Unstarted,
            "await-action" => Self::AwaitAction,
            "await-challenge" => Self::AwaitChallenge,
            "await-prove" => Self::AwaitProve,
            "await-block" => Self::AwaitBlock,
            "await-lose-influence" => Self::AwaitLoseInfluence,
            "await-exchange" => Self::AwaitExchange,
            "game-over" => Self::GameOver,
            _ => return None,
        })
    }
}
