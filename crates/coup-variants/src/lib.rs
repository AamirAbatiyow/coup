#![forbid(unsafe_code)]

//! Coup room configuration and variant rules.
//!
//! Named presets freeze standard 2–6 player Coup. Variants are separate
//! [`RoomConfig`] values: official two-player draft, Inquisitor court, timers,
//! starting coins, and Coup thresholds.

mod apply;
mod card;
mod coins;
mod command;
mod config;
mod error;
mod ids;
mod invariants;
mod legal;
mod phase;
mod query;
mod rng;
mod role;
mod setup;
mod simulate;
mod state;
mod timeout;

pub use apply::{apply, force_resolve_open_block};
pub use card::{Card, COPIES_PER_ROLE, COURT_SIZE};
pub use coins::Coins;
pub use command::{Action, Command};
pub use config::{
    CoupRules, RawRoomConfig, RoomConfig, StandardFingerprint, StartingCoins, Timers,
    TwoPlayerSetup,
};
pub use error::{ApplyError, ConfigError, SetupError};
pub use ids::{CardId, PlayerId, TimerMillis};
pub use invariants::{assert_invariants, check_invariants, InvariantFailure};
pub use legal::{has_legal_move, legal_moves, LegalMove};
pub use phase::{ChallengeSource, Continuation, DraftState, Phase};
pub use rng::Rng;
pub use role::{CourtRoles, Role};
pub use setup::{build_deck, create_game};
pub use simulate::{simulate_game, simulate_many, SimulationFailure, SimulationReport};
pub use state::{GameState, PlayerState};
pub use timeout::{timeout_command, timer_for_phase};

/// Standard-mode fingerprint. Tests compare this against [`RoomConfig::standard`].
pub fn standard_fingerprint() -> StandardFingerprint {
    RoomConfig::standard().fingerprint()
}
