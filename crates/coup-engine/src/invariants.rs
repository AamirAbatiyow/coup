use crate::legal::has_legal_move;
use crate::query::{collect_all_cards, living_players, player_coins};
use crate::types::{role_counts, GameState, Phase, CARD_COUNT, COPIES_PER_ROLE, ROLES};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InvariantFailure {
    pub code: &'static str,
    pub message: String,
}

pub fn check_invariants(state: &GameState) -> Option<InvariantFailure> {
    let cards = collect_all_cards(state);
    if cards.len() != CARD_COUNT {
        return Some(InvariantFailure {
            code: "cardCount",
            message: format!("expected {CARD_COUNT} cards, found {}", cards.len()),
        });
    }
    let mut ids: Vec<&str> = cards.iter().map(|card| card.id.as_str()).collect();
    ids.sort();
    ids.dedup();
    if ids.len() != cards.len() {
        return Some(InvariantFailure {
            code: "duplicateCard",
            message: "duplicate card id in play".into(),
        });
    }
    let counts = role_counts(&cards);
    for (index, role) in ROLES.iter().enumerate() {
        if counts[index] != COPIES_PER_ROLE {
            return Some(InvariantFailure {
                code: "cardMultiset",
                message: format!(
                    "expected {COPIES_PER_ROLE} {}, found {}",
                    role.as_str(),
                    counts[index]
                ),
            });
        }
    }
    for player in &state.players {
        if player.coins < 0 {
            return Some(InvariantFailure {
                code: "negativeCoins",
                message: format!("player {} has invalid coins {}", player.id, player.coins),
            });
        }
    }
    if state.treasury < 0 {
        return Some(InvariantFailure {
            code: "negativeCoins",
            message: format!("treasury has invalid coins {}", state.treasury),
        });
    }
    if player_coins(state) + state.treasury != state.bank {
        return Some(InvariantFailure {
            code: "coinAccounting",
            message: format!(
                "coins {} + treasury {} != bank {}",
                player_coins(state),
                state.treasury,
                state.bank
            ),
        });
    }
    if let Phase::GameOver { winner } = &state.phase {
        let living = living_players(state);
        if living.len() != 1 || living[0].id != *winner {
            return Some(InvariantFailure {
                code: "winner",
                message: "terminal state must have exactly one living winner".into(),
            });
        }
        return None;
    }
    if !has_legal_move(state) {
        return Some(InvariantFailure {
            code: "deadlock",
            message: format!("no legal move in phase {}", state.phase.kind()),
        });
    }
    if living_players(state).len() <= 1 {
        return Some(InvariantFailure {
            code: "winner",
            message: "non-terminal state must have at least two living players".into(),
        });
    }
    None
}

pub fn assert_invariants(state: &GameState) {
    if let Some(failure) = check_invariants(state) {
        panic!("{}: {}", failure.code, failure.message);
    }
}
