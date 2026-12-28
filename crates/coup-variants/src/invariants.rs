use crate::card::{COPIES_PER_ROLE, COURT_SIZE};
use crate::config::TwoPlayerSetup;
use crate::legal::has_legal_move;
use crate::phase::Phase;
use crate::role::Role;
use crate::state::GameState;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InvariantFailure {
    CardCount {
        found: usize,
    },
    DuplicateCard,
    RoleMultiset {
        role: Role,
        found: usize,
    },
    UnknownRole {
        role: Role,
    },
    CoinAccounting {
        players: u16,
        treasury: u16,
        bank: u16,
    },
    Deadlock,
    Winner,
    InfluenceBounds,
    DraftShape,
}

pub fn check_invariants(state: &GameState) -> Result<(), InvariantFailure> {
    let cards = state.all_cards();
    if cards.len() != COURT_SIZE {
        return Err(InvariantFailure::CardCount { found: cards.len() });
    }
    let mut ids: Vec<u8> = cards.iter().map(|card| card.id.raw()).collect();
    ids.sort_unstable();
    ids.dedup();
    if ids.len() != cards.len() {
        return Err(InvariantFailure::DuplicateCard);
    }

    let roles = state.config.court().roles();
    for card in &cards {
        if !roles.contains(&card.role) {
            return Err(InvariantFailure::UnknownRole { role: card.role });
        }
    }

    let draft_in_progress = matches!(state.phase, Phase::Draft(_));
    let used_draft = state.config.two_player_setup() == TwoPlayerSetup::OfficialDraft
        && state.players.len() == 2
        && !state.removed.is_empty();
    if !draft_in_progress && !used_draft {
        for role in roles {
            let found = cards.iter().filter(|card| card.role == *role).count();
            if found != COPIES_PER_ROLE {
                return Err(InvariantFailure::RoleMultiset { role: *role, found });
            }
        }
    }

    if draft_in_progress {
        if let Phase::Draft(draft) = &state.phase {
            if draft.sets.len() != 2 || draft.third.len() != 5 {
                return Err(InvariantFailure::DraftShape);
            }
        }
    }

    for player in &state.players {
        if player.influences.len() > 2 {
            return Err(InvariantFailure::InfluenceBounds);
        }
        if player.revealed.len() > 2 {
            return Err(InvariantFailure::InfluenceBounds);
        }
    }

    let player_coins = state.player_coins().get();
    let treasury = state.treasury.get();
    let bank = state.bank.get();
    if player_coins.saturating_add(treasury) != bank {
        return Err(InvariantFailure::CoinAccounting {
            players: player_coins,
            treasury,
            bank,
        });
    }

    match &state.phase {
        Phase::GameOver { winner } => {
            let living = state.living_ids();
            if living.len() != 1 || living.first() != Some(winner) {
                return Err(InvariantFailure::Winner);
            }
        }
        _ => {
            if state.living_count() < 2 && !draft_in_progress {
                return Err(InvariantFailure::Winner);
            }
            if !has_legal_move(state) {
                return Err(InvariantFailure::Deadlock);
            }
        }
    }
    Ok(())
}

pub fn assert_invariants(state: &GameState) {
    if let Err(failure) = check_invariants(state) {
        panic!("invariant failed: {failure:?} phase={:?}", state.phase);
    }
}
