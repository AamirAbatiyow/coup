//! Independent declarative reference specification of base Coup.
//!
//! The model is written as a transition relation δ(s, p, c) over explicit
//! predicates. It does not import the engine crate. Court shuffles use the
//! shared oracle only so traces are comparable.

mod create;
mod invariants;
mod legal;
mod model;
mod observe;
mod predicates;

pub use create::{create_game, create_world};
pub use invariants::{check_invariants, InvariantFailure};
pub use legal::legal_moves;
pub use model::apply;
pub use observe::project_state_for_player;
pub use predicates::*;
