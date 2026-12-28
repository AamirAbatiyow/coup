use serde::{Deserialize, Serialize};

use crate::types::{Action, GameState, Phase, PlayerId, Role, MAX_PLAYERS};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerPublic {
    pub coins: u8,
    pub revealed: [Option<Role>; 2],
    pub hidden_count: u8,
    pub alive: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PhaseView {
    AwaitAction {
        actor: PlayerId,
        must_coup: bool,
    },
    AwaitChallenge {
        claimant: PlayerId,
        role: Role,
        action: Action,
        pending: u8,
        block: bool,
    },
    AwaitProve {
        claimant: PlayerId,
        role: Role,
        challenger: PlayerId,
    },
    AwaitBlock {
        actor: PlayerId,
        action: Action,
        pending: u8,
    },
    AwaitReveal {
        player: PlayerId,
    },
    AwaitExchange {
        actor: PlayerId,
        drawn: Option<[Role; 2]>,
        hidden: Option<[Option<Role>; 2]>,
    },
    GameOver {
        winner: PlayerId,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerView {
    pub viewer: PlayerId,
    pub player_count: u8,
    pub treasury: u8,
    pub deck_len: u8,
    pub current: PlayerId,
    pub players: [PlayerPublic; MAX_PLAYERS],
    pub own_hidden: [Option<Role>; 2],
    pub phase: PhaseView,
}

pub fn project_for_player(
    state: &GameState,
    player_id: PlayerId,
) -> Result<PlayerView, crate::EngineError> {
    if player_id.index() >= state.player_count as usize {
        return Err(crate::EngineError::InvalidPlayer);
    }

    let mut players = [PlayerPublic {
        coins: 0,
        revealed: [None, None],
        hidden_count: 0,
        alive: false,
    }; MAX_PLAYERS];

    for (i, player) in state
        .players
        .iter()
        .copied()
        .enumerate()
        .take(state.player_count as usize)
    {
        let mut revealed = [None, None];
        for (slot, card) in player.cards.iter().enumerate() {
            if let Some(card) = card {
                if card.revealed {
                    revealed[slot] = Some(card.role);
                }
            }
        }
        players[i] = PlayerPublic {
            coins: player.coins,
            revealed,
            hidden_count: player.hidden_count(),
            alive: player.alive(),
        };
    }

    let viewer = state.players[player_id.index()];
    let mut own_hidden = [None, None];
    for (slot, card) in viewer.cards.iter().enumerate() {
        if let Some(card) = card {
            if !card.revealed {
                own_hidden[slot] = Some(card.role);
            }
        }
    }

    Ok(PlayerView {
        viewer: player_id,
        player_count: state.player_count,
        treasury: state.treasury,
        deck_len: state.deck_len,
        current: state.current,
        players,
        own_hidden,
        phase: project_phase(state, player_id),
    })
}

fn project_phase(state: &GameState, viewer: PlayerId) -> PhaseView {
    match state.phase {
        Phase::AwaitAction => PhaseView::AwaitAction {
            actor: state.current,
            must_coup: state.players[state.current.index()].coins >= 10,
        },
        Phase::AwaitChallenge { claim, pending } => PhaseView::AwaitChallenge {
            claimant: claim.claimant(),
            role: claim.role(),
            action: match claim {
                crate::types::Claim::Action { action, .. }
                | crate::types::Claim::Block { action, .. } => action,
            },
            pending,
            block: matches!(claim, crate::types::Claim::Block { .. }),
        },
        Phase::AwaitProve { claim, challenger } => PhaseView::AwaitProve {
            claimant: claim.claimant(),
            role: claim.role(),
            challenger,
        },
        Phase::AwaitBlock { pending } => PhaseView::AwaitBlock {
            actor: state.current,
            action: state.pending_action.expect("block window needs an action"),
            pending,
        },
        Phase::AwaitReveal { player, .. } => PhaseView::AwaitReveal { player },
        Phase::AwaitExchange { drawn } => {
            let actor = state.current;
            if viewer == actor {
                PhaseView::AwaitExchange {
                    actor,
                    drawn: Some([drawn[0].role, drawn[1].role]),
                    hidden: Some(project_for_hidden(state, actor)),
                }
            } else {
                PhaseView::AwaitExchange {
                    actor,
                    drawn: None,
                    hidden: None,
                }
            }
        }
        Phase::GameOver { winner } => PhaseView::GameOver { winner },
    }
}

fn project_for_hidden(state: &GameState, player: PlayerId) -> [Option<Role>; 2] {
    let mut hidden = [None, None];
    for (slot, card) in state.players[player.index()].cards.iter().enumerate() {
        if let Some(card) = card {
            if !card.revealed {
                hidden[slot] = Some(card.role);
            }
        }
    }
    hidden
}
