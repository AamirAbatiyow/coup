use crate::engine::Game;
use crate::types::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpectatorPlayer {
    pub id: PlayerId,
    pub name: String,
    pub coins: u32,
    pub influence_count: usize,
    pub revealed: Vec<Role>,
    pub alive: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpectatorView {
    pub turn: u32,
    pub actor: PlayerId,
    pub treasury: u32,
    pub deck_count: usize,
    pub phase: Phase,
    pub players: Vec<SpectatorPlayer>,
    pub winner: Option<PlayerId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GodPlayer {
    pub id: PlayerId,
    pub name: String,
    pub coins: u32,
    pub influences: Vec<Role>,
    pub revealed: Vec<Role>,
    pub alive: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GodView {
    pub turn: u32,
    pub actor: PlayerId,
    pub treasury: u32,
    pub deck: Vec<Role>,
    pub phase: Phase,
    pub players: Vec<GodPlayer>,
    pub winner: Option<PlayerId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerView {
    pub public: SpectatorView,
    pub you: PlayerId,
    pub influences: Vec<Role>,
    pub exchange_drawn: Option<Vec<Role>>,
}

pub fn spectator_view(game: &Game) -> SpectatorView {
    SpectatorView {
        turn: game.turn,
        actor: game.actor,
        treasury: game.treasury,
        deck_count: game.deck.len(),
        phase: redact_phase(&game.phase),
        players: game
            .players
            .iter()
            .map(|p| SpectatorPlayer {
                id: p.id,
                name: p.name.clone(),
                coins: p.coins,
                influence_count: p.influences.len(),
                revealed: p.revealed.iter().map(|c| c.role).collect(),
                alive: p.alive(),
            })
            .collect(),
        winner: game.winner(),
    }
}

pub fn god_view(game: &Game) -> GodView {
    GodView {
        turn: game.turn,
        actor: game.actor,
        treasury: game.treasury,
        deck: game.deck.iter().map(|c| c.role).collect(),
        phase: game.phase.clone(),
        players: game
            .players
            .iter()
            .map(|p| GodPlayer {
                id: p.id,
                name: p.name.clone(),
                coins: p.coins,
                influences: p.influences.iter().map(|c| c.role).collect(),
                revealed: p.revealed.iter().map(|c| c.role).collect(),
                alive: p.alive(),
            })
            .collect(),
        winner: game.winner(),
    }
}

pub fn player_view(game: &Game, viewer: PlayerId) -> Result<PlayerView, Error> {
    let you = game.player(viewer)?;
    let exchange_drawn = match &game.phase {
        Phase::AwaitExchange { actor, drawn } if *actor == viewer => {
            Some(drawn.iter().map(|c| c.role).collect())
        }
        _ => None,
    };
    Ok(PlayerView {
        public: spectator_view(game),
        you: viewer,
        influences: you.influences.iter().map(|c| c.role).collect(),
        exchange_drawn,
    })
}

fn redact_phase(phase: &Phase) -> Phase {
    match phase {
        Phase::AwaitExchange { actor, .. } => Phase::AwaitExchange {
            actor: *actor,
            drawn: Vec::new(),
        },
        other => other.clone(),
    }
}
