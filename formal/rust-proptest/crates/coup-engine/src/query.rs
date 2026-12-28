use coup_obs::{is_alive, Action, ActionKind, Card, GameState, Phase, PlayerId, PlayerState, Role};

pub fn clone_state(state: &GameState) -> GameState {
    state.clone()
}

pub fn get_player(state: &GameState, id: PlayerId) -> Option<&PlayerState> {
    state.players.iter().find(|player| player.id == id)
}

pub fn require_player(state: &GameState, id: PlayerId) -> &PlayerState {
    get_player(state, id).unwrap_or_else(|| panic!("missing player {id}"))
}

pub fn replace_player(state: &GameState, next: PlayerState) -> GameState {
    let mut out = state.clone();
    for player in &mut out.players {
        if player.id == next.id {
            *player = next;
            return out;
        }
    }
    out
}

pub fn living_players(state: &GameState) -> Vec<&PlayerState> {
    state.players.iter().filter(|p| is_alive(p)).collect()
}

pub fn living_ids(state: &GameState) -> Vec<PlayerId> {
    living_players(state).into_iter().map(|p| p.id).collect()
}

pub fn other_living_ids(state: &GameState, except: PlayerId) -> Vec<PlayerId> {
    living_ids(state)
        .into_iter()
        .filter(|id| *id != except)
        .collect()
}

pub fn next_living_actor(state: &GameState, from: PlayerId) -> PlayerId {
    let ids: Vec<PlayerId> = state.players.iter().map(|p| p.id).collect();
    let start = ids
        .iter()
        .position(|id| *id == from)
        .unwrap_or_else(|| panic!("missing actor {from}"));

    #[cfg(feature = "mutant-wrong-turn")]
    {
        // MUTANT: skip the immediate successor and take the following seat.
        for step in 2..=(ids.len() + 1) {
            let id = ids[(start + step) % ids.len()];
            if let Some(player) = get_player(state, id) {
                if is_alive(player) {
                    return id;
                }
            }
        }
    }

    #[cfg(not(feature = "mutant-wrong-turn"))]
    {
        for step in 1..=ids.len() {
            let id = ids[(start + step) % ids.len()];
            if let Some(player) = get_player(state, id) {
                if is_alive(player) {
                    return id;
                }
            }
        }
    }

    panic!("no living actor");
}

pub fn pending_exchange_cards(state: &GameState) -> &[Card] {
    match &state.phase {
        Phase::AwaitExchange { drawn, .. } => drawn,
        _ => &[],
    }
}

pub fn collect_all_cards(state: &GameState) -> Vec<Card> {
    let mut cards = Vec::new();
    for player in &state.players {
        cards.extend(player.influences.iter().copied());
        cards.extend(player.revealed.iter().copied());
    }
    cards.extend(state.deck.iter().copied());
    cards.extend(pending_exchange_cards(state).iter().copied());
    cards
}

pub fn player_coins(state: &GameState) -> u32 {
    state.players.iter().map(|p| p.coins).sum()
}

pub fn matching_influence_indexes(player: &PlayerState, role: Role) -> Vec<usize> {
    player
        .influences
        .iter()
        .enumerate()
        .filter(|(_, card)| card.role == role)
        .map(|(index, _)| index)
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

pub fn legal_block_roles(kind: ActionKind) -> &'static [Role] {
    match kind {
        ActionKind::ForeignAid => &[Role::Duke],
        ActionKind::Steal => &[Role::Captain, Role::Ambassador],
        ActionKind::Assassinate => &[Role::Contessa],
        _ => &[],
    }
}

pub fn is_blockable(kind: ActionKind) -> bool {
    !legal_block_roles(kind).is_empty()
}
