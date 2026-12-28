use serde::{Deserialize, Serialize};

use crate::action::{Action, ClaimSource, PhaseKind};
use crate::ids::{Card, PlayerId, Role};
use crate::state::{Phase, Player};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DomainEvent {
    GameStarted {
        seed: u64,
        bank: u16,
        treasury: u16,
        players: Vec<Player>,
        deck: Vec<Card>,
    },
    ActionDeclared {
        actor: PlayerId,
        action: Action,
    },
    CoinsPaid {
        player: PlayerId,
        amount: u16,
    },
    ChallengeOpened {
        claimant: PlayerId,
        claim: Role,
        source: ClaimSource,
    },
    BlockOpened {
        action: Action,
    },
    PlayerPassed {
        player: PlayerId,
    },
    ChallengeDeclared {
        challenger: PlayerId,
        claimant: PlayerId,
        claim: Role,
    },
    BlockDeclared {
        blocker: PlayerId,
        claim: Role,
    },
    ClaimProved {
        claimant: PlayerId,
        card: Card,
    },
    DeckReplaced {
        deck: Vec<Card>,
    },
    CardDrawn {
        player: PlayerId,
        card: Card,
    },
    ClaimConceded {
        claimant: PlayerId,
    },
    InfluenceLost {
        player: PlayerId,
        card: Card,
    },
    PlayerEliminated {
        player: PlayerId,
        coins_returned: u16,
    },
    CoinsMoved {
        from: CoinLoc,
        to: CoinLoc,
        amount: u16,
    },
    ExchangeTaken {
        player: PlayerId,
        drawn: Vec<Card>,
    },
    ExchangeResolved {
        player: PlayerId,
        kept: Vec<Card>,
        returned: Vec<Card>,
    },
    ActionCancelled {
        reason: String,
    },
    ActionResolved {
        action: Action,
    },
    TurnStarted {
        turn: u32,
        actor: PlayerId,
    },
    GameEnded {
        winner: PlayerId,
    },
    PhaseEntered {
        phase: Phase,
    },
}

impl DomainEvent {
    pub fn name(&self) -> &'static str {
        match self {
            DomainEvent::GameStarted { .. } => "GameStarted",
            DomainEvent::ActionDeclared { .. } => "ActionDeclared",
            DomainEvent::CoinsPaid { .. } => "CoinsPaid",
            DomainEvent::ChallengeOpened { .. } => "ChallengeOpened",
            DomainEvent::BlockOpened { .. } => "BlockOpened",
            DomainEvent::PlayerPassed { .. } => "PlayerPassed",
            DomainEvent::ChallengeDeclared { .. } => "ChallengeDeclared",
            DomainEvent::BlockDeclared { .. } => "BlockDeclared",
            DomainEvent::ClaimProved { .. } => "ClaimProved",
            DomainEvent::DeckReplaced { .. } => "DeckReplaced",
            DomainEvent::CardDrawn { .. } => "CardDrawn",
            DomainEvent::ClaimConceded { .. } => "ClaimConceded",
            DomainEvent::InfluenceLost { .. } => "InfluenceLost",
            DomainEvent::PlayerEliminated { .. } => "PlayerEliminated",
            DomainEvent::CoinsMoved { .. } => "CoinsMoved",
            DomainEvent::ExchangeTaken { .. } => "ExchangeTaken",
            DomainEvent::ExchangeResolved { .. } => "ExchangeResolved",
            DomainEvent::ActionCancelled { .. } => "ActionCancelled",
            DomainEvent::ActionResolved { .. } => "ActionResolved",
            DomainEvent::TurnStarted { .. } => "TurnStarted",
            DomainEvent::GameEnded { .. } => "GameEnded",
            DomainEvent::PhaseEntered { .. } => "PhaseEntered",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CoinLoc {
    Treasury,
    Player(PlayerId),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventRecord {
    pub seq: u64,
    pub turn: u32,
    pub phase: PhaseKind,
    pub event: DomainEvent,
}
