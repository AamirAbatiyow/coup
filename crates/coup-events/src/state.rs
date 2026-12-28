use serde::{Deserialize, Serialize};

use crate::action::{Action, ClaimSource, PhaseKind, Resume};
use crate::ids::{Card, PlayerId, Role};

pub const BANK: u16 = 50;
pub const STARTING_COINS: u16 = 2;
pub const DECK_SIZE: usize = 15;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Player {
    pub id: PlayerId,
    pub coins: u16,
    pub influence: Vec<Card>,
    pub revealed: Vec<Card>,
    pub eliminated: bool,
}

impl Player {
    pub fn living(&self) -> bool {
        !self.eliminated
    }

    pub fn holds_role(&self, role: Role) -> bool {
        self.influence.iter().any(|card| card.role == role)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    Unstarted,
    AwaitAction {
        actor: PlayerId,
    },
    AwaitChallenge {
        actor: PlayerId,
        action: Action,
        claimant: PlayerId,
        claim: Role,
        source: ClaimSource,
        pending: Vec<PlayerId>,
    },
    AwaitProve {
        actor: PlayerId,
        action: Action,
        claimant: PlayerId,
        claim: Role,
        source: ClaimSource,
        challenger: PlayerId,
    },
    AwaitBlock {
        actor: PlayerId,
        action: Action,
        pending: Vec<PlayerId>,
    },
    AwaitLoseInfluence {
        player: PlayerId,
        resume: Resume,
    },
    AwaitExchange {
        actor: PlayerId,
        pool: Vec<Card>,
    },
    GameOver {
        winner: PlayerId,
    },
}

impl Phase {
    pub fn kind(&self) -> PhaseKind {
        match self {
            Phase::Unstarted => PhaseKind::Unstarted,
            Phase::AwaitAction { .. } => PhaseKind::AwaitAction,
            Phase::AwaitChallenge { .. } => PhaseKind::AwaitChallenge,
            Phase::AwaitProve { .. } => PhaseKind::AwaitProve,
            Phase::AwaitBlock { .. } => PhaseKind::AwaitBlock,
            Phase::AwaitLoseInfluence { .. } => PhaseKind::AwaitLoseInfluence,
            Phase::AwaitExchange { .. } => PhaseKind::AwaitExchange,
            Phase::GameOver { .. } => PhaseKind::GameOver,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingAction {
    pub actor: PlayerId,
    pub action: Action,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameState {
    pub started: bool,
    pub seed: u64,
    pub bank: u16,
    pub treasury: u16,
    pub players: Vec<Player>,
    pub deck: Vec<Card>,
    pub turn: u32,
    pub phase: Phase,
    pub pending: Option<PendingAction>,
    pub holding: Vec<Card>,
}

impl GameState {
    pub fn unstarted() -> Self {
        Self {
            started: false,
            seed: 0,
            bank: BANK,
            treasury: BANK,
            players: Vec::new(),
            deck: Vec::new(),
            turn: 0,
            phase: Phase::Unstarted,
            pending: None,
            holding: Vec::new(),
        }
    }

    pub fn player(&self, id: PlayerId) -> Option<&Player> {
        self.players.iter().find(|p| p.id == id)
    }

    pub fn player_mut(&mut self, id: PlayerId) -> Option<&mut Player> {
        self.players.iter_mut().find(|p| p.id == id)
    }

    pub fn living_ids(&self) -> Vec<PlayerId> {
        self.players
            .iter()
            .filter(|p| p.living())
            .map(|p| p.id)
            .collect()
    }

    pub fn living_count(&self) -> usize {
        self.players.iter().filter(|p| p.living()).count()
    }

    pub fn winner(&self) -> Option<PlayerId> {
        match self.phase {
            Phase::GameOver { winner } => Some(winner),
            _ => None,
        }
    }

    pub fn next_living_after(&self, id: PlayerId) -> Option<PlayerId> {
        if self.players.is_empty() {
            return None;
        }
        let n = self.players.len();
        let start = id.0 as usize;
        for offset in 1..=n {
            let idx = (start + offset) % n;
            let player = &self.players[idx];
            if player.living() {
                return Some(player.id);
            }
        }
        None
    }

    pub fn responders_after(&self, actor: PlayerId) -> Vec<PlayerId> {
        let mut out = Vec::new();
        if self.players.is_empty() {
            return out;
        }
        let n = self.players.len();
        let start = actor.0 as usize;
        for offset in 1..n {
            let idx = (start + offset) % n;
            let player = &self.players[idx];
            if player.living() {
                out.push(player.id);
            }
        }
        out
    }
}
