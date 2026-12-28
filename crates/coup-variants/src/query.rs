use crate::coins::Coins;
use crate::command::Action;
use crate::ids::PlayerId;
use crate::role::{CourtRoles, Role};
use crate::state::GameState;

pub fn claimed_role(config_court: CourtRoles, action: &Action) -> Option<Role> {
    match action {
        Action::Tax => Some(Role::Duke),
        Action::Assassinate { .. } => Some(Role::Assassin),
        Action::Steal { .. } => Some(Role::Captain),
        Action::Exchange => Some(Role::Ambassador),
        Action::InquisitorExchange | Action::Examine { .. } => Some(Role::Inquisitor),
        Action::Income | Action::ForeignAid | Action::Coup { .. } => {
            let _ = config_court;
            None
        }
    }
}

pub fn action_cost(state: &GameState, action: &Action) -> Coins {
    match action {
        Action::Coup { .. } => state.config.coup().cost,
        Action::Assassinate { .. } => Coins::new(3),
        Action::Income
        | Action::ForeignAid
        | Action::Tax
        | Action::Steal { .. }
        | Action::Exchange
        | Action::InquisitorExchange
        | Action::Examine { .. } => Coins::ZERO,
    }
}

pub fn is_blockable(action: &Action) -> bool {
    matches!(
        action,
        Action::ForeignAid | Action::Steal { .. } | Action::Assassinate { .. }
    )
}

pub fn block_roles(court: CourtRoles, action: &Action) -> &'static [Role] {
    match action {
        Action::ForeignAid => &[Role::Duke],
        Action::Steal { .. } => court.steal_block_roles(),
        Action::Assassinate { .. } => &[Role::Contessa],
        Action::Income
        | Action::Coup { .. }
        | Action::Tax
        | Action::Exchange
        | Action::InquisitorExchange
        | Action::Examine { .. } => &[],
    }
}

pub fn eligible_blockers(state: &GameState, actor: PlayerId, action: &Action) -> Vec<PlayerId> {
    match action {
        Action::ForeignAid => state
            .living_ids()
            .into_iter()
            .filter(|id| *id != actor)
            .collect(),
        Action::Steal { target } | Action::Assassinate { target } => {
            if state.player(*target).map(|p| p.living()).unwrap_or(false) {
                vec![*target]
            } else {
                Vec::new()
            }
        }
        Action::Income
        | Action::Coup { .. }
        | Action::Tax
        | Action::Exchange
        | Action::InquisitorExchange
        | Action::Examine { .. } => Vec::new(),
    }
}

pub fn must_coup(state: &GameState, actor: PlayerId) -> bool {
    state
        .player(actor)
        .map(|player| player.coins >= state.config.coup().mandatory_at)
        .unwrap_or(false)
}

pub fn living_opponents(state: &GameState, actor: PlayerId) -> Vec<PlayerId> {
    state
        .living_ids()
        .into_iter()
        .filter(|id| *id != actor)
        .collect()
}
