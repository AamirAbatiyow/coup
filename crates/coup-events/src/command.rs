use serde::{Deserialize, Serialize};

use crate::action::Action;
use crate::ids::{CardId, PlayerId, Role};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Command {
    Start {
        player_count: u8,
        seed: u64,
    },
    Act {
        player: PlayerId,
        action: Action,
    },
    Pass {
        player: PlayerId,
    },
    Challenge {
        player: PlayerId,
    },
    Block {
        player: PlayerId,
        claim: Role,
    },
    Prove {
        player: PlayerId,
        card: CardId,
    },
    Concede {
        player: PlayerId,
    },
    Reveal {
        player: PlayerId,
        card: CardId,
    },
    ReturnCards {
        player: PlayerId,
        cards: [CardId; 2],
    },
}

impl Command {
    pub fn actor(&self) -> Option<PlayerId> {
        match self {
            Command::Start { .. } => None,
            Command::Act { player, .. }
            | Command::Pass { player }
            | Command::Challenge { player }
            | Command::Block { player, .. }
            | Command::Prove { player, .. }
            | Command::Concede { player }
            | Command::Reveal { player, .. }
            | Command::ReturnCards { player, .. } => Some(*player),
        }
    }
}
