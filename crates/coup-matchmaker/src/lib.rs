//! Sharded room registry, quick-match queue, and lobby directory for Coup.
//!
//! Lookups map a 4-letter [`RoomCode`] onto one of 64 room shards. Each room
//! carries its own mutex, so two tables never share a lock. Private invite
//! rooms stay out of the lobby. Public rooms feed quick-match and the lobby
//! directory. Idle and abandoned rooms expire from per-shard activity indexes.

#![deny(unsafe_code)]

mod clock;
mod matchmaker;
mod types;

pub use clock::{Clock, ManualClock, SystemClock};
pub use matchmaker::{Matchmaker, Sweeper};
pub use types::{
    LobbyEntry, MatchmakerConfig, MatchmakerError, MatchmakerStats, PlayerId, QuickMatchOutcome,
    RoomCode, RoomPhase, RoomView, Visibility, MAX_PLAYERS, MIN_PLAYERS,
};
