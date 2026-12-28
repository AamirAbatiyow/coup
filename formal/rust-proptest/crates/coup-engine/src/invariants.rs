use crate::legal::has_legal_move;
use crate::query::{collect_all_cards, living_players, player_coins};
use coup_obs::{role_counts, GameState, Phase, CARD_COUNT, COPIES_PER_ROLE};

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
    let mut ids: Vec<u8> = cards.iter().map(|card| card.id).collect();
    ids.sort_unstable();
    let unique = {
        let mut copy = ids.clone();
        copy.dedup();
        copy.len()
    };
    if unique != cards.len() {
        return Some(InvariantFailure {
            code: "duplicateCard",
            message: "duplicate card id in play".into(),
        });
    }
    let counts = role_counts(&cards);
    for (index, count) in counts.iter().enumerate() {
        if *count != COPIES_PER_ROLE {
            return Some(InvariantFailure {
                code: "cardMultiset",
                message: format!("expected {COPIES_PER_ROLE} of role {index}, found {count}"),
            });
        }
    }
    let coins = player_coins(state);
    if coins.checked_add(state.treasury) != Some(state.bank) {
        return Some(InvariantFailure {
            code: "coinAccounting",
            message: format!(
                "coins {coins} + treasury {} != bank {}",
                state.treasury, state.bank
            ),
        });
    }
    if let Phase::GameOver { winner } = state.phase {
        let living = living_players(state);
        if living.len() != 1 || living[0].id != winner {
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
            message: format!("no legal move in phase {}", state.phase.kind_name()),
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
