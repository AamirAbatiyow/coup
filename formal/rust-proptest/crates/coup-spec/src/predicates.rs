//! Mathematical predicates of Coup.
//!
//! Each function is a named proposition over a game state. The transition
//! relation is defined exclusively in terms of these predicates.

use coup_obs::{
    Action, ActionKind, GameState, PlayerId, PlayerState, Role, ASSASSINATE_COST, COUP_COST,
    MUST_COUP_COINS,
};

pub fn player(state: &GameState, id: PlayerId) -> Option<&PlayerState> {
    state.players.iter().find(|p| p.id == id)
}

pub fn living(state: &GameState) -> impl Iterator<Item = &PlayerState> {
    state.players.iter().filter(|p| p.is_alive())
}

pub fn living_ids(state: &GameState) -> Vec<PlayerId> {
    living(state).map(|p| p.id).collect()
}

pub fn living_except(state: &GameState, except: PlayerId) -> Vec<PlayerId> {
    living_ids(state)
        .into_iter()
        .filter(|id| *id != except)
        .collect()
}

pub fn alive(state: &GameState, id: PlayerId) -> bool {
    player(state, id).map(|p| p.is_alive()).unwrap_or(false)
}

pub fn coins(state: &GameState, id: PlayerId) -> u32 {
    player(state, id).map(|p| p.coins).unwrap_or(0)
}

/// Last player with influence.
pub fn unique_winner(state: &GameState) -> Option<PlayerId> {
    let ids = living_ids(state);
    if ids.len() == 1 {
        Some(ids[0])
    } else {
        None
    }
}

/// Clockwise successor among living players.
pub fn next_living(state: &GameState, from: PlayerId) -> Option<PlayerId> {
    let n = state.players.len();
    if n == 0 {
        return None;
    }
    let start = state.players.iter().position(|p| p.id == from)?;
    for step in 1..=n {
        let candidate = &state.players[(start + step) % n];
        if candidate.is_alive() {
            return Some(candidate.id);
        }
    }
    None
}

pub fn claimed_role(action: &Action) -> Option<Role> {
    match action {
        Action::Tax => Some(Role::Duke),
        Action::Assassinate { .. } => Some(Role::Assassin),
        Action::Steal { .. } => Some(Role::Captain),
        Action::Exchange => Some(Role::Ambassador),
        Action::Income | Action::ForeignAid | Action::Coup { .. } => None,
    }
}

pub fn block_roles(kind: ActionKind) -> &'static [Role] {
    match kind {
        ActionKind::ForeignAid => &[Role::Duke],
        ActionKind::Steal => &[Role::Captain, Role::Ambassador],
        ActionKind::Assassinate => &[Role::Contessa],
        ActionKind::Income | ActionKind::Coup | ActionKind::Tax | ActionKind::Exchange => &[],
    }
}

pub fn is_blockable(action: &Action) -> bool {
    !block_roles(action.kind()).is_empty()
}

/// Who may attempt to block `action` declared by `actor`.
pub fn eligible_blockers(state: &GameState, actor: PlayerId, action: &Action) -> Vec<PlayerId> {
    match action {
        Action::ForeignAid => living_except(state, actor),
        Action::Steal { target } | Action::Assassinate { target } => {
            if alive(state, *target) {
                vec![*target]
            } else {
                Vec::new()
            }
        }
        _ => Vec::new(),
    }
}

pub fn must_coup(state: &GameState, actor: PlayerId) -> bool {
    coins(state, actor) >= MUST_COUP_COINS
}

pub fn can_afford_coup(state: &GameState, actor: PlayerId) -> bool {
    coins(state, actor) >= COUP_COST
}

pub fn can_afford_assassinate(state: &GameState, actor: PlayerId) -> bool {
    coins(state, actor) >= ASSASSINATE_COST
}

pub fn matching_indexes(state: &GameState, id: PlayerId, role: Role) -> Vec<usize> {
    player(state, id)
        .map(|p| {
            p.influences
                .iter()
                .enumerate()
                .filter(|(_, c)| c.role == role)
                .map(|(i, _)| i)
                .collect()
        })
        .unwrap_or_default()
}
