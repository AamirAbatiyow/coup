use crate::engine::{Game, Phase, Role, BANK, ROLE_COPIES};

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum InvariantError {
    #[error("card partition is not 15")]
    CardCount,
    #[error("role multiset is wrong")]
    RoleMultiset,
    #[error("coin conservation failed: players+treasury={got} bank={BANK}")]
    Coins { got: u16 },
    #[error("negative coins")]
    NegativeCoins,
    #[error("non-terminal state has no living actor")]
    Deadlock,
    #[error("terminal state winner mismatch")]
    Winner,
}

pub fn check_game(game: &Game) -> Result<(), InvariantError> {
    let mut counts = [0usize; 5];
    let mut cards = 0usize;
    for p in &game.players {
        for c in &p.cards {
            cards += 1;
            counts[role_index(c.role)] += 1;
        }
        if p.coins > BANK {
            return Err(InvariantError::NegativeCoins);
        }
    }
    for role in &game.deck {
        cards += 1;
        counts[role_index(*role)] += 1;
    }
    if cards != 15 {
        return Err(InvariantError::CardCount);
    }
    if counts.iter().any(|c| *c != ROLE_COPIES) {
        return Err(InvariantError::RoleMultiset);
    }
    let coins: u16 = game.players.iter().map(|p| p.coins).sum::<u16>() + game.treasury;
    if coins != BANK {
        return Err(InvariantError::Coins { got: coins });
    }
    match game.phase {
        Phase::GameOver { winner } => {
            let living: Vec<u8> = game
                .players
                .iter()
                .enumerate()
                .filter(|(_, p)| p.alive())
                .map(|(i, _)| i as u8)
                .collect();
            if living != vec![winner] {
                return Err(InvariantError::Winner);
            }
        }
        _ => {
            if crate::engine::living_ids(game).is_empty() {
                return Err(InvariantError::Deadlock);
            }
        }
    }
    Ok(())
}

fn role_index(role: Role) -> usize {
    match role {
        Role::Duke => 0,
        Role::Assassin => 1,
        Role::Captain => 2,
        Role::Ambassador => 3,
        Role::Contessa => 4,
    }
}
