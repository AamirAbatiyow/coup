#![deny(unsafe_code)]

pub mod action;
pub mod command;
pub mod debugger;
pub mod engine;
pub mod error;
pub mod event;
pub mod fold;
pub mod ids;
pub mod invariants;
pub mod log;
pub mod repro;
pub mod rng;
pub mod session;
pub mod sim;
pub mod state;

pub use action::{Action, ClaimSource, PhaseKind, Resume};
pub use command::Command;
pub use debugger::{Debugger, Inspection, TimelineEntry};
pub use engine::{decide, legal_commands};
pub use error::{DebugError, FoldError, InvariantError, Reject, TraceError};
pub use event::{CoinLoc, DomainEvent, EventRecord};
pub use fold::{apply_event, fold, fold_prefixes};
pub use ids::{Card, CardId, PlayerId, Role};
pub use invariants::check_invariants;
pub use log::EventLog;
pub use repro::{
    assert_trace_replays, export_regression_test, observe_commands, shrink_trace, Failure,
    FailureKind, Observation, Trace,
};
pub use session::{replay_commands, Session, SessionError};
pub use sim::{play_random_game, play_random_game_with, player_count_for_seed, PlayedGame};
pub use state::{GameState, Phase, Player};
