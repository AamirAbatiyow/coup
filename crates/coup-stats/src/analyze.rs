use crate::boundary::validate_log;
use crate::error::StatsError;
use crate::event::GameEvent;
use crate::metrics::{live_report, post_game_report};
use crate::report::{LiveGameReport, PostGameGameReport};
use crate::trace::reconstruct;

/// Analyze public match stats. Safe to call while a game is live.
///
/// Hidden events may be present on an authoritative log; this function never
/// copies face-down cards or bluff-truth into the returned report.
pub fn analyze_game_live(events: &[GameEvent]) -> Result<LiveGameReport, StatsError> {
    let validated = validate_log(events)?;
    let trace = reconstruct(events, validated)?;
    Ok(live_report(&trace))
}

/// Analyze bluff-truth metrics, comeback, and awards after `GameOver`.
pub fn analyze_game_post_game(events: &[GameEvent]) -> Result<PostGameGameReport, StatsError> {
    let validated = validate_log(events)?;
    if !validated.saw_game_over {
        return Err(StatsError::GameNotOver);
    }
    let trace = reconstruct(events, validated)?;
    post_game_report(&trace)
}
