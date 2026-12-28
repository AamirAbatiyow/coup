//! Belief-tracking Coup bots.
//!
//! Every policy reads [`coup_table::Observation`] only. Hidden opponent cards
//! never enter this crate.

mod belief;
mod endgame;
mod policy;
mod search;
mod shark;

pub use belief::Belief;
pub use policy::{choose, Difficulty};

use coup_table::{Command, Observation, Rng};

/// Select a legal command for `difficulty` from a player observation.
pub fn act(difficulty: Difficulty, obs: &Observation, rng: &mut Rng) -> Command {
    choose(difficulty, obs, rng)
}
