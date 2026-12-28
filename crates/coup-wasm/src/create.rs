use crate::rng::{shuffle, Rng};
use crate::types::{
    Card, CardId, EngineError, ErrorCode, GameState, Phase, PlayerId, PlayerState, CARD_COUNT,
    COPIES_PER_ROLE, DEFAULT_BANK, MAX_PLAYERS, MIN_PLAYERS, ROLES, STARTING_INFLUENCE,
};

pub fn standard_deck() -> Vec<Card> {
    let mut cards = Vec::with_capacity(CARD_COUNT);
    let mut n = 0usize;
    for role in ROLES {
        for _ in 0..COPIES_PER_ROLE {
            cards.push(Card {
                id: CardId(format!("card-{n}")),
                role,
            });
            n += 1;
        }
    }
    cards
}

fn starting_coins(player_count: usize, index: usize, start_index: usize) -> u32 {
    if player_count == 2 && index == start_index {
        1
    } else {
        2
    }
}

pub fn create_game(
    player_ids: &[String],
    seed: u32,
    starting_player_id: Option<&str>,
    bank: Option<u32>,
) -> Result<GameState, EngineError> {
    if player_ids.len() < MIN_PLAYERS || player_ids.len() > MAX_PLAYERS {
        return Err(EngineError::new(
            ErrorCode::InvalidSetup,
            "Coup requires 2 to 6 players",
        ));
    }
    if player_ids.iter().any(|id| id.is_empty()) {
        return Err(EngineError::new(
            ErrorCode::InvalidSetup,
            "player id must be non-empty",
        ));
    }
    let mut unique = player_ids.to_vec();
    unique.sort();
    unique.dedup();
    if unique.len() != player_ids.len() {
        return Err(EngineError::new(
            ErrorCode::InvalidSetup,
            "player ids must be unique",
        ));
    }

    let start_raw = starting_player_id.unwrap_or(&player_ids[0]);
    let start_index = player_ids
        .iter()
        .position(|id| id == start_raw)
        .ok_or_else(|| {
            EngineError::new(
                ErrorCode::InvalidSetup,
                "starting player is not in the game",
            )
        })?;
    let start_id = PlayerId(start_raw.to_string());
    let bank = bank.unwrap_or(DEFAULT_BANK);

    let mut rng = Rng::from_seed(seed);
    let mut deck = standard_deck();
    shuffle(&mut deck, &mut rng);

    let mut players = Vec::with_capacity(player_ids.len());
    let mut cursor = 0usize;
    let mut paid = 0u32;
    for (index, id) in player_ids.iter().enumerate() {
        let influences = deck[cursor..cursor + STARTING_INFLUENCE].to_vec();
        cursor += STARTING_INFLUENCE;
        let coins = starting_coins(player_ids.len(), index, start_index);
        paid += coins;
        players.push(PlayerState {
            id: PlayerId(id.clone()),
            coins,
            influences,
            revealed: Vec::new(),
        });
    }
    if paid > bank {
        return Err(EngineError::new(
            ErrorCode::InvalidSetup,
            "bank is too small for starting coins",
        ));
    }

    Ok(GameState {
        players,
        deck: deck[cursor..].to_vec(),
        treasury: bank - paid,
        bank,
        phase: Phase::AwaitAction {
            actor: start_id.clone(),
        },
        actor: start_id,
        turn: 1,
        rng_state: rng.state(),
    })
}
