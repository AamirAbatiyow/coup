use crate::rng::{shuffle, Rng};
use crate::types::{
    cards_from_roles, role_counts, standard_deck, GameSetup, GameState, Phase, PlayerState,
    CARD_COUNT, COPIES_PER_ROLE, DEFAULT_BANK, ROLES, STARTING_INFLUENCE,
};

#[derive(Clone, Debug)]
pub struct CreateGameInput<'a> {
    pub player_ids: &'a [String],
    pub starting_player_id: Option<&'a str>,
    pub bank: Option<i32>,
}

fn starting_coins(player_count: usize, index: usize, start_index: usize) -> i32 {
    if player_count == 2 && index == start_index {
        1
    } else {
        2
    }
}

pub fn create_game(input: CreateGameInput<'_>, rng: &mut dyn Rng) -> Result<GameState, String> {
    if input.player_ids.len() < 2 || input.player_ids.len() > 6 {
        return Err("Coup requires 2 to 6 players".into());
    }
    let mut unique = input.player_ids.to_vec();
    unique.sort();
    unique.dedup();
    if unique.len() != input.player_ids.len() {
        return Err("player ids must be unique".into());
    }
    if input.player_ids.iter().any(|id| id.is_empty()) {
        return Err("player id must be non-empty".into());
    }
    let start_id = input
        .starting_player_id
        .unwrap_or(&input.player_ids[0])
        .to_string();
    let start_index = input
        .player_ids
        .iter()
        .position(|id| id == &start_id)
        .ok_or_else(|| "starting player is not in the game".to_string())?;

    let bank = input.bank.unwrap_or(DEFAULT_BANK);
    let deck = shuffle(&standard_deck(), rng);
    let mut players = Vec::new();
    let mut cursor = 0;
    let mut paid = 0;
    for (index, id) in input.player_ids.iter().enumerate() {
        let influences = deck[cursor..cursor + STARTING_INFLUENCE].to_vec();
        cursor += STARTING_INFLUENCE;
        let coins = starting_coins(input.player_ids.len(), index, start_index);
        paid += coins;
        players.push(PlayerState {
            id: id.clone(),
            coins,
            influences,
            revealed: Vec::new(),
        });
    }
    if paid > bank {
        return Err("bank is too small for starting coins".into());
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
    })
}

pub fn create_game_from_setup(setup: &GameSetup) -> Result<GameState, String> {
    if setup.players.len() < 2 || setup.players.len() > 6 {
        return Err("Coup requires 2 to 6 players".into());
    }
    let ids: Vec<&str> = setup.players.iter().map(|player| player.id.as_str()).collect();
    let mut unique = ids.clone();
    unique.sort();
    unique.dedup();
    if unique.len() != ids.len() {
        return Err("player ids must be unique".into());
    }
    if !ids.contains(&setup.actor.as_str()) {
        return Err("actor is not in the game".into());
    }

    let mut used = [0usize; 5];
    let mut next_id = 0usize;
    let mut players = Vec::new();
    for player in &setup.players {
        if player.coins < 0 {
            return Err("coins must be a non-negative integer".into());
        }
        if player.influences.len() + player.revealed.len() != 2 {
            return Err("each player must account for exactly 2 cards".into());
        }
        if player.influences.len() > 2 {
            return Err("a player cannot hold more than 2 live influences".into());
        }
        for role in player.influences.iter().chain(player.revealed.iter()) {
            let idx = crate::types::role_index(*role);
            if used[idx] >= COPIES_PER_ROLE {
                return Err(format!("too many {} cards in setup", role.as_str()));
            }
            used[idx] += 1;
        }
        let (influences, next) = cards_from_roles(&player.influences, next_id);
        next_id = next;
        let (revealed, next) = cards_from_roles(&player.revealed, next_id);
        next_id = next;
        players.push(PlayerState {
            id: player.id.clone(),
            coins: player.coins,
            influences,
            revealed,
        });
    }
    for role in &setup.deck {
        let idx = crate::types::role_index(*role);
        if used[idx] >= COPIES_PER_ROLE {
            return Err(format!("too many {} cards in setup", role.as_str()));
        }
        used[idx] += 1;
    }
    let (deck, _) = cards_from_roles(&setup.deck, next_id);
    let mut all = Vec::new();
    for player in &players {
        all.extend(player.influences.iter().cloned());
        all.extend(player.revealed.iter().cloned());
    }
    all.extend(deck.iter().cloned());
    let counts = role_counts(&all);
    for (index, role) in ROLES.iter().enumerate() {
        if counts[index] != COPIES_PER_ROLE {
            return Err(format!(
                "setup must contain exactly {COPIES_PER_ROLE} {} cards",
                role.as_str()
            ));
        }
    }
    if all.len() != CARD_COUNT {
        return Err("setup must account for all 15 cards".into());
    }
    if setup.treasury < 0 {
        return Err("treasury must be a non-negative integer".into());
    }
    let coin_sum: i32 = players.iter().map(|player| player.coins).sum();
    let bank = setup.bank.unwrap_or(setup.treasury + coin_sum);
    if setup.treasury + coin_sum != bank {
        return Err("setup coins must equal the bank".into());
    }
    let actor_player = players
        .iter()
        .find(|player| player.id == setup.actor)
        .ok_or_else(|| "actor must be a living player".to_string())?;
    if !actor_player.alive() {
        return Err("actor must be a living player".into());
    }
    Ok(GameState {
        players,
        deck,
        treasury: setup.treasury,
        bank,
        phase: Phase::AwaitAction {
            actor: setup.actor.clone(),
        },
        actor: setup.actor.clone(),
        turn: 1,
    })
}
