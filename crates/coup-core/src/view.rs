use serde::{Deserialize, Serialize};

use crate::engine::{legal_commands, Action, Command, Game, Phase, Role};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PublicPlayer {
    pub id: u8,
    pub coins: u16,
    pub influence: u8,
    pub revealed: Vec<Role>,
    pub alive: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhaseView {
    AwaitAction {
        turn: u8,
    },
    AwaitActionChallenge {
        actor: u8,
        action: Action,
        waiting: Vec<u8>,
    },
    AwaitProve {
        actor: u8,
        action: Action,
        claimant: u8,
        challenger: u8,
        claim: Role,
    },
    AwaitBlock {
        actor: u8,
        action: Action,
        waiting: Vec<u8>,
    },
    AwaitBlockChallenge {
        actor: u8,
        action: Action,
        blocker: u8,
        claim: Role,
        waiting: Vec<u8>,
    },
    AwaitLose {
        player: u8,
    },
    AwaitExchange {
        player: u8,
        hold: u8,
    },
    GameOver {
        winner: u8,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlayerView {
    pub seq: u64,
    pub you: u8,
    pub treasury: u16,
    pub deck_len: u8,
    pub turn: u8,
    pub phase: PhaseView,
    pub players: Vec<PublicPlayer>,
    pub hand: Vec<Role>,
    pub legal: Vec<Command>,
}

pub fn project(game: &Game, you: u8) -> PlayerView {
    let players = game
        .players
        .iter()
        .enumerate()
        .map(|(i, p)| PublicPlayer {
            id: i as u8,
            coins: p.coins,
            influence: p.influence(),
            revealed: p
                .cards
                .iter()
                .filter(|c| c.revealed)
                .map(|c| c.role)
                .collect(),
            alive: p.alive(),
        })
        .collect();
    let hand = game.players[you as usize]
        .cards
        .iter()
        .filter(|c| !c.revealed)
        .map(|c| c.role)
        .collect();
    PlayerView {
        seq: game.seq,
        you,
        treasury: game.treasury,
        deck_len: game.deck.len() as u8,
        turn: game.turn,
        phase: phase_view(game),
        players,
        hand,
        legal: legal_commands(game, you),
    }
}

fn phase_view(game: &Game) -> PhaseView {
    match &game.phase {
        Phase::AwaitAction => PhaseView::AwaitAction { turn: game.turn },
        Phase::AwaitActionChallenge { pending, waiting } => PhaseView::AwaitActionChallenge {
            actor: pending.actor,
            action: pending.action,
            waiting: waiting.clone(),
        },
        Phase::AwaitProve {
            pending,
            challenger,
            claim,
            kind,
        } => {
            let claimant = match kind {
                crate::engine::ClaimKind::Action => pending.actor,
                crate::engine::ClaimKind::Block { blocker, .. } => *blocker,
            };
            PhaseView::AwaitProve {
                actor: pending.actor,
                action: pending.action,
                claimant,
                challenger: *challenger,
                claim: *claim,
            }
        }
        Phase::AwaitBlock { pending, waiting } => PhaseView::AwaitBlock {
            actor: pending.actor,
            action: pending.action,
            waiting: waiting.clone(),
        },
        Phase::AwaitBlockChallenge {
            pending,
            blocker,
            claim,
            waiting,
        } => PhaseView::AwaitBlockChallenge {
            actor: pending.actor,
            action: pending.action,
            blocker: *blocker,
            claim: *claim,
            waiting: waiting.clone(),
        },
        Phase::AwaitLose { player, .. } => PhaseView::AwaitLose { player: *player },
        Phase::AwaitExchange { player } => PhaseView::AwaitExchange {
            player: *player,
            hold: game.players[*player as usize]
                .cards
                .iter()
                .filter(|c| !c.revealed)
                .count() as u8,
        },
        Phase::GameOver { winner } => PhaseView::GameOver { winner: *winner },
    }
}

pub fn public_card_count(view: &PlayerView) -> u8 {
    let mut n = view.deck_len;
    for p in &view.players {
        n = n.saturating_add(p.influence);
        n = n.saturating_add(p.revealed.len() as u8);
    }
    if let PhaseView::AwaitExchange { hold, player } = view.phase {
        let inf = view.players[player as usize].influence;
        n = n.saturating_add(hold.saturating_sub(inf));
    }
    n
}
