//! Bounded formal model checker for base Coup.
//!
//! The crate owns a pure state machine, canonical hashing, player projections,
//! and a BFS/DFS explorer that discharges five invariants on every reached state.

pub mod check;
pub mod engine;
pub mod explore;
pub mod model;
pub mod scenarios;

pub use check::{check_state, CheckFailure, Invariant};
pub use engine::{legal_moves, successors, Move};
pub use explore::{explore, explore_bfs, explore_dfs, ExploreConfig, ExploreReport, SearchOrder};
pub use model::{Action, Game, Phase, Role, Setup};
pub use scenarios::{adversarial_starts, reduced_deck_starts};
