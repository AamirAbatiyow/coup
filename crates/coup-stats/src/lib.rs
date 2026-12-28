//! Pure Coup event-stream analyzer.
//!
//! `coup-stats` folds an authoritative game log into per-player and
//! room-session stats. Live reports expose only public facts. Bluff frequency,
//! bluff survival, and the hidden-card truth behind unchallenged claims are
//! computed only after `GameOver`.

#![forbid(unsafe_code)]

mod analyze;
mod awards;
mod boundary;
mod domain;
mod error;
mod event;
mod ids;
mod metrics;
mod report;
mod session;
mod trace;

pub use analyze::{analyze_game_live, analyze_game_post_game};
pub use boundary::parse_event_log;
pub use domain::{
    ActionKind, ClaimKind, DealtHand, InfluenceLossReason, PlayerSnapshot, Role, Seat,
};
pub use error::StatsError;
pub use event::{public_projection, EventVisibility, GameEvent};
pub use ids::{GameId, PlayerId, RoomId};
pub use report::{
    Award, AwardKind, BluffStats, Comeback, LiveGameReport, LivePlayerStats,
    LiveSessionPlayerStats, LiveSessionReport, PostGameGameReport, PostGamePlayerStats,
    PostGameSessionPlayerStats, PostGameSessionReport, RoomSession,
};
pub use session::{analyze_session_live, analyze_session_post_game};

/// Parse JSON and produce a live report in one boundary call.
pub fn analyze_live_json(json: &str) -> Result<LiveGameReport, StatsError> {
    let events = parse_event_log(json)?;
    analyze_game_live(&events)
}

/// Parse JSON and produce a post-game report in one boundary call.
pub fn analyze_post_game_json(json: &str) -> Result<PostGameGameReport, StatsError> {
    let events = parse_event_log(json)?;
    analyze_game_post_game(&events)
}
