use crate::query::collect_all_cards;
use crate::types::{GameState, Role, CARD_COUNT, COPIES_PER_ROLE, ROLES};

pub fn check_invariants(state: &GameState) -> Result<(), String> {
    let cards = collect_all_cards(state);
    if cards.len() != CARD_COUNT {
        return Err(format!(
            "expected {CARD_COUNT} cards, found {}",
            cards.len()
        ));
    }
    let mut ids: Vec<&str> = cards.iter().map(|card| card.id.0.as_str()).collect();
    ids.sort();
    ids.dedup();
    if ids.len() != CARD_COUNT {
        return Err("card ids are not unique".to_string());
    }
    for role in ROLES {
        let count = cards.iter().filter(|card| card.role == role).count();
        if count != COPIES_PER_ROLE {
            return Err(format!(
                "expected {COPIES_PER_ROLE} {} cards, found {count}",
                role_name(role)
            ));
        }
    }
    let coins: u32 = state.players.iter().map(|player| player.coins).sum::<u32>() + state.treasury;
    if coins != state.bank {
        return Err(format!(
            "coin total {coins} does not equal bank {}",
            state.bank
        ));
    }
    match &state.phase {
        crate::types::Phase::GameOver { winner } => {
            let living: Vec<_> = state
                .players
                .iter()
                .filter(|player| player.is_alive())
                .collect();
            if living.len() != 1 || living[0].id != *winner {
                return Err("game over state must have exactly one living winner".to_string());
            }
        }
        _ => {
            if crate::legal::legal_moves(&crate::query::view_from_state(state))
                .map(|moves| moves.is_empty())
                .unwrap_or(true)
            {
                return Err("non-terminal state has no legal command".to_string());
            }
        }
    }
    Ok(())
}

fn role_name(role: Role) -> &'static str {
    match role {
        Role::Duke => "duke",
        Role::Assassin => "assassin",
        Role::Captain => "captain",
        Role::Ambassador => "ambassador",
        Role::Contessa => "contessa",
    }
}
