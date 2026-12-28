//! Shared observational vocabulary for Coup formal verification.
//!
//! This crate contains **no game rules**. It defines the public state
//! language, the deterministic court-shuffle oracle used so traces are
//! comparable, and canonical encodings used by the differential checker.

mod encode;
mod rng;
mod types;

pub use encode::{canonical_state, hidden_card_ids, project_for, projection_json};
pub use rng::{create_rng, draw_cards, shuffle, Rng};
pub use types::*;

pub const COPIES_PER_ROLE: usize = 3;
pub const CARD_COUNT: usize = 15;
pub const DEFAULT_BANK: u32 = 50;
pub const STARTING_INFLUENCE: usize = 2;
pub const COUP_COST: u32 = 7;
pub const ASSASSINATE_COST: u32 = 3;
pub const MUST_COUP_COINS: u32 = 10;

pub fn standard_deck() -> Vec<Card> {
    let mut cards = Vec::with_capacity(CARD_COUNT);
    let mut n = 0u8;
    for role in ROLES {
        for _ in 0..COPIES_PER_ROLE {
            cards.push(Card { id: n, role });
            n += 1;
        }
    }
    cards
}

pub fn role_counts(cards: &[Card]) -> [usize; 5] {
    let mut counts = [0usize; 5];
    for card in cards {
        counts[card.role.index()] += 1;
    }
    counts
}
