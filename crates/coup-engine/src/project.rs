use crate::query::get_player;
use crate::types::{
    Card, GameState, Phase, ProjectedCard, ProjectedPhase, ProjectedPlayer, ProjectedState,
    PublicCard,
};

fn visible_card(card: &Card) -> ProjectedCard {
    ProjectedCard::Visible {
        id: card.id.clone(),
        role: card.role,
    }
}

fn hidden_card() -> ProjectedCard {
    ProjectedCard::Hidden
}

fn public_card(card: &Card) -> PublicCard {
    PublicCard {
        id: card.id.clone(),
        role: card.role,
    }
}

fn project_player(state: &GameState, viewer: &str, player_id: &str) -> ProjectedPlayer {
    let player = get_player(state, player_id).expect("unknown player");
    let own = player.id == viewer;
    ProjectedPlayer {
        id: player.id.clone(),
        coins: player.coins,
        influence_count: player.influences.len(),
        influences: player
            .influences
            .iter()
            .map(|card| if own { visible_card(card) } else { hidden_card() })
            .collect(),
        revealed: player.revealed.iter().map(public_card).collect(),
        eliminated: !player.alive(),
    }
}

fn project_phase(state: &GameState, viewer: &str) -> ProjectedPhase {
    match &state.phase {
        Phase::AwaitExchange { actor, drawn } => {
            let drawn_proj = if actor == viewer {
                drawn.iter().map(visible_card).collect()
            } else {
                drawn.iter().map(|_| hidden_card()).collect()
            };
            ProjectedPhase::Exchange {
                actor: actor.clone(),
                drawn: drawn_proj,
                drawn_count: drawn.len(),
            }
        }
        other => ProjectedPhase::Public(other.clone()),
    }
}

pub fn project_state_for_player(state: &GameState, player_id: &str) -> ProjectedState {
    ProjectedState {
        players: state
            .players
            .iter()
            .map(|player| project_player(state, player_id, &player.id))
            .collect(),
        deck_count: state.deck.len(),
        treasury: state.treasury,
        bank: state.bank,
        phase: project_phase(state, player_id),
        actor: state.actor.clone(),
        turn: state.turn,
    }
}

pub fn hidden_card_ids_for_viewer(state: &GameState, viewer: &str) -> Vec<String> {
    let mut hidden = Vec::new();
    for card in &state.deck {
        hidden.push(card.id.clone());
    }
    for player in &state.players {
        if player.id == viewer {
            continue;
        }
        for card in &player.influences {
            hidden.push(card.id.clone());
        }
    }
    if let Phase::AwaitExchange { actor, drawn } = &state.phase {
        if actor != viewer {
            for card in drawn {
                hidden.push(card.id.clone());
            }
        }
    }
    hidden
}
