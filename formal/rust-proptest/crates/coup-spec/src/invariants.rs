use crate::legal::legal_moves;
use crate::predicates::{living_ids, unique_winner};
use coup_obs::{role_counts, GameState, Phase, CARD_COUNT, COPIES_PER_ROLE};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InvariantFailure {
    pub code: &'static str,
    pub message: String,
}

fn all_cards(state: &GameState) -> Vec<coup_obs::Card> {
    let mut cards = Vec::new();
    for player in &state.players {
        cards.extend(player.influences.iter().copied());
        cards.extend(player.revealed.iter().copied());
    }
    cards.extend(state.deck.iter().copied());
    if let Phase::AwaitExchange { drawn, .. } = &state.phase {
        cards.extend(drawn.iter().copied());
    }
    cards
}

pub fn check_invariants(state: &GameState) -> Option<InvariantFailure> {
    let cards = all_cards(state);
    if cards.len() != CARD_COUNT {
        return Some(InvariantFailure {
            code: "cardCount",
            message: format!("expected {CARD_COUNT} cards, found {}", cards.len()),
        });
    }
    let mut ids: Vec<u8> = cards.iter().map(|c| c.id).collect();
    ids.sort_unstable();
    ids.dedup();
    if ids.len() != cards.len() {
        return Some(InvariantFailure {
            code: "duplicateCard",
            message: "duplicate card id in play".into(),
        });
    }
    let counts = role_counts(&cards);
    for (i, count) in counts.iter().enumerate() {
        if *count != COPIES_PER_ROLE {
            return Some(InvariantFailure {
                code: "cardMultiset",
                message: format!("role {i} count {count}"),
            });
        }
    }
    let mut coin_sum = 0u32;
    for player in &state.players {
        coin_sum = coin_sum.saturating_add(player.coins);
    }
    if coin_sum.saturating_add(state.treasury) != state.bank {
        return Some(InvariantFailure {
            code: "coinAccounting",
            message: format!(
                "coins {coin_sum} + treasury {} != bank {}",
                state.treasury, state.bank
            ),
        });
    }
    if let Phase::GameOver { winner } = state.phase {
        let living = living_ids(state);
        if living.len() != 1 || living[0] != winner {
            return Some(InvariantFailure {
                code: "winner",
                message: "terminal state must have exactly one living winner".into(),
            });
        }
        return None;
    }
    if legal_moves(state).is_empty() {
        return Some(InvariantFailure {
            code: "deadlock",
            message: format!("no legal move in phase {}", state.phase.kind_name()),
        });
    }
    if living_ids(state).len() <= 1 {
        return Some(InvariantFailure {
            code: "winner",
            message: "non-terminal state must have at least two living players".into(),
        });
    }
    if unique_winner(state).is_some() {
        return Some(InvariantFailure {
            code: "winner",
            message: "unique living player in a non-terminal state".into(),
        });
    }
    None
}
