use crate::types::{Action, Card, GameState, PlayerState, Role};

pub fn get_player<'a>(state: &'a GameState, id: &str) -> Option<&'a PlayerState> {
    state.players.iter().find(|player| player.id == id)
}

pub fn require_player<'a>(state: &'a GameState, id: &str) -> &'a PlayerState {
    get_player(state, id).unwrap_or_else(|| panic!("missing player {id}"))
}

pub fn replace_player(state: &GameState, next: PlayerState) -> GameState {
    let mut cloned = state.clone();
    if let Some(slot) = cloned.players.iter_mut().find(|player| player.id == next.id) {
        *slot = next;
    }
    cloned
}

pub fn living_players(state: &GameState) -> Vec<&PlayerState> {
    state.players.iter().filter(|player| player.alive()).collect()
}

pub fn living_ids(state: &GameState) -> Vec<String> {
    living_players(state)
        .into_iter()
        .map(|player| player.id.clone())
        .collect()
}

pub fn other_living_ids(state: &GameState, except: &str) -> Vec<String> {
    living_ids(state)
        .into_iter()
        .filter(|id| id != except)
        .collect()
}

pub fn next_living_actor(state: &GameState, from: &str) -> String {
    let ids: Vec<&str> = state.players.iter().map(|player| player.id.as_str()).collect();
    let start = ids
        .iter()
        .position(|id| *id == from)
        .unwrap_or_else(|| panic!("missing actor {from}"));
    for step in 1..=ids.len() {
        let id = ids[(start + step) % ids.len()];
        if let Some(player) = get_player(state, id) {
            if player.alive() {
                return id.to_string();
            }
        }
    }
    panic!("no living actor");
}

pub fn pending_exchange_cards(state: &GameState) -> &[Card] {
    match &state.phase {
        crate::Phase::AwaitExchange { drawn, .. } => drawn,
        _ => &[],
    }
}

pub fn collect_all_cards(state: &GameState) -> Vec<Card> {
    let mut cards = Vec::new();
    for player in &state.players {
        cards.extend(player.influences.iter().cloned());
        cards.extend(player.revealed.iter().cloned());
    }
    cards.extend(state.deck.iter().cloned());
    cards.extend(pending_exchange_cards(state).iter().cloned());
    cards
}

pub fn player_coins(state: &GameState) -> i32 {
    state.players.iter().map(|player| player.coins).sum()
}

pub fn matching_influence_indexes(player: &PlayerState, role: Role) -> Vec<usize> {
    player
        .influences
        .iter()
        .enumerate()
        .filter_map(|(index, card)| (card.role == role).then_some(index))
        .collect()
}

pub fn claimed_role_for_action(action: &Action) -> Option<Role> {
    match action {
        Action::Tax => Some(Role::Duke),
        Action::Assassinate { .. } => Some(Role::Assassin),
        Action::Steal { .. } => Some(Role::Captain),
        Action::Exchange => Some(Role::Ambassador),
        _ => None,
    }
}

pub fn legal_block_roles(action: &Action) -> &'static [Role] {
    match action {
        Action::ForeignAid => &[Role::Duke],
        Action::Steal { .. } => &[Role::Captain, Role::Ambassador],
        Action::Assassinate { .. } => &[Role::Contessa],
        _ => &[],
    }
}

pub fn is_blockable(action: &Action) -> bool {
    !legal_block_roles(action).is_empty()
}
