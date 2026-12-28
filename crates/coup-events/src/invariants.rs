use crate::error::InvariantError;
use crate::ids::Role;
use crate::state::{GameState, Phase, DECK_SIZE};

pub fn check_invariants(state: &GameState) -> Result<(), InvariantError> {
    if !state.started {
        return Ok(());
    }

    let mut cards = Vec::new();
    for player in &state.players {
        cards.extend(player.influence.iter().copied());
        cards.extend(player.revealed.iter().copied());
        if player.eliminated {
            if !player.influence.is_empty() {
                return Err(InvariantError::Message(format!(
                    "{} is eliminated but still holds influence",
                    player.id
                )));
            }
            if player.coins != 0 {
                return Err(InvariantError::Message(format!(
                    "{} is eliminated but still holds coins",
                    player.id
                )));
            }
        } else if matches!(state.phase, Phase::AwaitExchange { actor, .. } if actor == player.id) {
            if !player.influence.is_empty() {
                return Err(InvariantError::Message(
                    "exchanging player still has influence outside the pool".into(),
                ));
            }
        } else if player.influence.is_empty() || player.influence.len() > 2 {
            return Err(InvariantError::Message(format!(
                "{} has {} face-down cards",
                player.id,
                player.influence.len()
            )));
        }
    }
    cards.extend(state.deck.iter().copied());
    cards.extend(state.holding.iter().copied());

    if cards.len() != DECK_SIZE {
        return Err(InvariantError::Message(format!(
            "card count is {}, expected {DECK_SIZE}",
            cards.len()
        )));
    }

    let mut ids: Vec<u8> = cards.iter().map(|c| c.id.0).collect();
    ids.sort();
    ids.dedup();
    if ids.len() != DECK_SIZE {
        return Err(InvariantError::Message("duplicate card ids".into()));
    }

    for role in Role::ALL {
        let count = cards.iter().filter(|c| c.role == role).count();
        if count != 3 {
            return Err(InvariantError::Message(format!(
                "{role} count is {count}, expected 3"
            )));
        }
    }

    let coins: u16 = state.players.iter().map(|p| p.coins).sum::<u16>() + state.treasury;
    if coins != state.bank {
        return Err(InvariantError::Message(format!(
            "coin total {coins} != bank {}",
            state.bank
        )));
    }

    match &state.phase {
        Phase::GameOver { winner } => {
            if state.living_count() != 1 {
                return Err(InvariantError::Message(
                    "game over without a single living player".into(),
                ));
            }
            if state.living_ids() != vec![*winner] {
                return Err(InvariantError::Message(
                    "winner is not the living player".into(),
                ));
            }
        }
        Phase::Unstarted => {
            return Err(InvariantError::Message(
                "started game is still unstarted".into(),
            ));
        }
        _ => {
            if state.living_count() < 2 {
                return Err(InvariantError::Message(
                    "non-terminal state has fewer than 2 living players".into(),
                ));
            }
        }
    }
    Ok(())
}
