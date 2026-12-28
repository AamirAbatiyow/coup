use crate::domain::PlayerSnapshot;
use crate::ids::{GameId, PlayerId, RoomId};
use serde::{Deserialize, Serialize};

/// Public per-player counters that are safe to show while a game is live.
///
/// Challenge outcomes are public in Coup: a proved claim is shown, and a
/// conceded claim fails. Bluff-truth is absent from this type on purpose.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LivePlayerStats {
    pub player: PlayerId,
    pub name: String,
    pub actions: u32,
    pub claims: u32,
    pub challenges_made: u32,
    pub successful_challenges: u32,
    pub failed_challenges: u32,
    pub taxes_declared: u32,
    pub taxes_resolved: u32,
    pub assassinations_declared: u32,
    pub coups_declared: u32,
    pub influence_removed: u32,
    pub coins: u32,
    pub influence: u8,
    pub eliminated: bool,
}

/// Live match stats for one game. Contains no bluff-truth and no hidden cards.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LiveGameReport {
    pub room_id: RoomId,
    pub game_id: GameId,
    pub game_over: bool,
    pub winner: Option<PlayerId>,
    pub players: Vec<LivePlayerStats>,
    pub table: Vec<PlayerSnapshot>,
}

/// Post-game bluff metrics. These fields exist only on [`PostGameGameReport`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BluffStats {
    pub claims: u32,
    pub bluffs: u32,
    pub surviving_bluffs: u32,
    pub caught_bluffs: u32,
    pub bluff_frequency: f64,
    pub bluff_survival_rate: f64,
}

/// Full per-player stats after the authoritative log is closed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PostGamePlayerStats {
    pub live: LivePlayerStats,
    pub bluff: BluffStats,
}

/// Comeback measured as the largest standing deficit the winner recovered from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Comeback {
    pub player: PlayerId,
    pub deficit: i64,
}

/// Named post-game award. Ties keep every player who shares the top score.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AwardKind {
    MasterBluffer,
    HumanLieDetector,
    TaxCollector,
    ColdBlooded,
}

impl AwardKind {
    pub fn title(self) -> &'static str {
        match self {
            Self::MasterBluffer => "Master Bluffer",
            Self::HumanLieDetector => "Human Lie Detector",
            Self::TaxCollector => "Tax Collector",
            Self::ColdBlooded => "Cold-Blooded",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Award {
    pub kind: AwardKind,
    pub title: String,
    pub winners: Vec<PlayerId>,
    pub score: u32,
}

/// Post-game report for one finished game.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PostGameGameReport {
    pub room_id: RoomId,
    pub game_id: GameId,
    pub winner: PlayerId,
    pub players: Vec<PostGamePlayerStats>,
    pub biggest_comeback: Comeback,
    pub awards: Vec<Award>,
}

/// Aggregated live stats across every game in a room session.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LiveSessionPlayerStats {
    pub player: PlayerId,
    pub name: String,
    pub games_played: u32,
    pub wins: u32,
    pub claims: u32,
    pub successful_challenges: u32,
    pub failed_challenges: u32,
    pub taxes_resolved: u32,
    pub influence_removed: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LiveSessionReport {
    pub room_id: RoomId,
    pub games: Vec<LiveGameReport>,
    pub players: Vec<LiveSessionPlayerStats>,
}

/// Aggregated post-game stats for a room session whose games have all finished.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PostGameSessionPlayerStats {
    pub player: PlayerId,
    pub name: String,
    pub games_played: u32,
    pub wins: u32,
    pub claims: u32,
    pub bluffs: u32,
    pub surviving_bluffs: u32,
    pub bluff_frequency: f64,
    pub bluff_survival_rate: f64,
    pub successful_challenges: u32,
    pub failed_challenges: u32,
    pub taxes_resolved: u32,
    pub influence_removed: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PostGameSessionReport {
    pub room_id: RoomId,
    pub games: Vec<PostGameGameReport>,
    pub players: Vec<PostGameSessionPlayerStats>,
    pub biggest_comeback: Comeback,
    pub awards: Vec<Award>,
}

/// One room's sequence of game logs, including rematches.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomSession {
    pub room_id: RoomId,
    pub games: Vec<Vec<crate::event::GameEvent>>,
}
