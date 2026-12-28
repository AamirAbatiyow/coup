//! Public-information Coup bots. Hidden opponent cards never enter this crate.

mod belief;
mod policy;
mod search;

pub use belief::Belief;
pub use policy::{choose, timeout_command, Difficulty};
pub use search::ismcts;

use coup_engine::{Command, GameState, ProjectedState};

/// Choose a legal command from a player projection. The bot never reads hidden cards.
pub fn act(
    difficulty: Difficulty,
    state: &GameState,
    viewer: &str,
    seed: u64,
) -> Option<Command> {
    let projected = coup_engine::project_state_for_player(state, viewer);
    let legal = coup_engine::legal_moves_for_player(state, viewer);
    if legal.is_empty() {
        return None;
    }
    Some(choose(difficulty, &projected, viewer, &legal, seed))
}

pub fn observe(state: &GameState, viewer: &str) -> ProjectedState {
    coup_engine::project_state_for_player(state, viewer)
}
