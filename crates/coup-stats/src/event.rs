use crate::domain::{ActionKind, DealtHand, InfluenceLossReason, Role, Seat};
use crate::ids::{GameId, PlayerId, RoomId};
use serde::{Deserialize, Serialize};

/// Whether an event may be shown to players while a game is live.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventVisibility {
    Public,
    Hidden,
}

/// Authoritative Coup event consumed by the stats analyzer.
///
/// Hidden variants carry face-down cards. They belong on the server log and
/// must be stripped by [`crate::public_projection`] before a live client sees
/// the stream.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum GameEvent {
    GameStarted {
        room_id: RoomId,
        game_id: GameId,
        seats: Vec<Seat>,
    },
    CardsDealt {
        hands: Vec<DealtHand>,
    },
    ActionDeclared {
        actor: PlayerId,
        action: ActionKind,
        target: Option<PlayerId>,
    },
    BlockDeclared {
        blocker: PlayerId,
        claimed: Role,
    },
    ChallengeDeclared {
        challenger: PlayerId,
        claimant: PlayerId,
        claimed: Role,
    },
    ClaimProved {
        claimant: PlayerId,
        claimed: Role,
        challenger: PlayerId,
    },
    ClaimConceded {
        claimant: PlayerId,
        claimed: Role,
        challenger: PlayerId,
    },
    ClaimUnchallenged {
        claimant: PlayerId,
        claimed: Role,
    },
    CoinsChanged {
        player: PlayerId,
        coins: u32,
    },
    InfluenceRevealed {
        player: PlayerId,
        role: Role,
        reason: InfluenceLossReason,
        source: Option<PlayerId>,
    },
    CardReplaced {
        player: PlayerId,
        drawn: Role,
    },
    ExchangeCompleted {
        player: PlayerId,
        kept: Vec<Role>,
    },
    PlayerEliminated {
        player: PlayerId,
    },
    GameOver {
        winner: PlayerId,
    },
}

impl GameEvent {
    pub fn visibility(&self) -> EventVisibility {
        match self {
            Self::CardsDealt { .. }
            | Self::CardReplaced { .. }
            | Self::ExchangeCompleted { .. } => EventVisibility::Hidden,
            Self::GameStarted { .. }
            | Self::ActionDeclared { .. }
            | Self::BlockDeclared { .. }
            | Self::ChallengeDeclared { .. }
            | Self::ClaimProved { .. }
            | Self::ClaimConceded { .. }
            | Self::ClaimUnchallenged { .. }
            | Self::CoinsChanged { .. }
            | Self::InfluenceRevealed { .. }
            | Self::PlayerEliminated { .. }
            | Self::GameOver { .. } => EventVisibility::Public,
        }
    }

    pub fn is_hidden(&self) -> bool {
        matches!(self.visibility(), EventVisibility::Hidden)
    }
}

/// Drop hidden-card events so a live consumer never receives face-down roles.
pub fn public_projection(events: &[GameEvent]) -> Vec<GameEvent> {
    events
        .iter()
        .filter(|event| !event.is_hidden())
        .cloned()
        .collect()
}
