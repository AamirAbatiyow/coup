use super::legal::legal_commands;
use super::types::*;
use serde::Serialize;

#[derive(Clone, Copy, Debug)]
pub enum Viewer {
    Player(usize),
    Spectator,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub you: Option<usize>,
    pub phase: PhaseView,
    pub players: Vec<PlayerView>,
    pub court_count: usize,
    pub treasury: u8,
    pub log: Vec<String>,
    pub legal: Vec<Command>,
    pub winner: Option<usize>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerView {
    pub name: String,
    pub coins: u8,
    pub hidden_count: usize,
    pub hidden: Option<Vec<Role>>,
    pub revealed: Vec<Role>,
    pub alive: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PhaseView {
    AwaitingAction {
        actor: usize,
    },
    AwaitingActionChallenge {
        actor: usize,
        action: ActionView,
        pending: Vec<usize>,
    },
    AwaitingProve {
        claimant: usize,
        role: Role,
        challenger: usize,
        source: String,
        actor: usize,
        action: ActionView,
    },
    AwaitingBlock {
        actor: usize,
        action: ActionView,
        pending: Vec<usize>,
    },
    AwaitingBlockChallenge {
        actor: usize,
        action: ActionView,
        blocker: usize,
        role: Role,
        pending: Vec<usize>,
    },
    AwaitingInfluenceLoss {
        player: usize,
    },
    AwaitingExchange {
        player: usize,
        cards: Option<Vec<Role>>,
    },
    GameOver {
        winner: usize,
    },
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionView {
    pub name: String,
    pub target: Option<usize>,
    pub claim: Option<Role>,
}

pub fn project(game: &Game, viewer: Viewer) -> View {
    let you = match viewer {
        Viewer::Player(seat) => Some(seat),
        Viewer::Spectator => None,
    };
    let players = game
        .players
        .iter()
        .enumerate()
        .map(|(i, p)| PlayerView {
            name: p.name.clone(),
            coins: p.coins,
            hidden_count: p.hidden.len(),
            hidden: match viewer {
                Viewer::Player(seat) if seat == i => Some(p.hidden.clone()),
                _ => None,
            },
            revealed: p.revealed.clone(),
            alive: p.alive(),
        })
        .collect();
    let legal = match viewer {
        Viewer::Player(seat) => legal_commands(game, seat),
        Viewer::Spectator => Vec::new(),
    };
    View {
        you,
        phase: phase_view(game, viewer),
        players,
        court_count: game.deck.len(),
        treasury: game.treasury,
        log: game.log.clone(),
        legal,
        winner: game.winner(),
    }
}

fn phase_view(game: &Game, viewer: Viewer) -> PhaseView {
    match &game.phase {
        Phase::AwaitingAction { actor } => PhaseView::AwaitingAction { actor: *actor },
        Phase::AwaitingActionChallenge {
            actor,
            action,
            pending,
        } => PhaseView::AwaitingActionChallenge {
            actor: *actor,
            action: action_view(action),
            pending: pending.clone(),
        },
        Phase::AwaitingProve {
            claimant,
            role,
            challenger,
            source,
            actor,
            action,
            ..
        } => PhaseView::AwaitingProve {
            claimant: *claimant,
            role: *role,
            challenger: *challenger,
            source: match source {
                ClaimSource::Action => "action".into(),
                ClaimSource::Block => "block".into(),
            },
            actor: *actor,
            action: action_view(action),
        },
        Phase::AwaitingBlock {
            actor,
            action,
            pending,
        } => PhaseView::AwaitingBlock {
            actor: *actor,
            action: action_view(action),
            pending: pending.clone(),
        },
        Phase::AwaitingBlockChallenge {
            actor,
            action,
            block,
            pending,
        } => PhaseView::AwaitingBlockChallenge {
            actor: *actor,
            action: action_view(action),
            blocker: block.player,
            role: block.role,
            pending: pending.clone(),
        },
        Phase::AwaitingInfluenceLoss { player, .. } => {
            PhaseView::AwaitingInfluenceLoss { player: *player }
        }
        Phase::AwaitingExchange { player, drawn } => PhaseView::AwaitingExchange {
            player: *player,
            cards: match viewer {
                Viewer::Player(seat) if seat == *player => {
                    let mut cards = game.players[*player].hidden.clone();
                    cards.extend(drawn);
                    Some(cards)
                }
                _ => None,
            },
        },
        Phase::GameOver { winner } => PhaseView::GameOver { winner: *winner },
    }
}

fn action_view(action: &Action) -> ActionView {
    ActionView {
        name: action.label().to_string(),
        target: action.target(),
        claim: action.actor_claim(),
    }
}
