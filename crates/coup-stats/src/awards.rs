use crate::ids::PlayerId;
use crate::report::{Award, AwardKind, PostGamePlayerStats, PostGameSessionPlayerStats};

pub(crate) fn game_awards(players: &[PostGamePlayerStats]) -> Vec<Award> {
    let scored: Vec<ScoredPlayer> = players
        .iter()
        .map(|player| ScoredPlayer {
            id: player.live.player.clone(),
            surviving_bluffs: player.bluff.surviving_bluffs,
            bluffs: player.bluff.bluffs,
            successful_challenges: player.live.successful_challenges,
            taxes_resolved: player.live.taxes_resolved,
            influence_removed: player.live.influence_removed,
        })
        .collect();
    awards_from_scores(&scored)
}

pub(crate) fn session_awards(players: &[PostGameSessionPlayerStats]) -> Vec<Award> {
    let scored: Vec<ScoredPlayer> = players
        .iter()
        .map(|player| ScoredPlayer {
            id: player.player.clone(),
            surviving_bluffs: player.surviving_bluffs,
            bluffs: player.bluffs,
            successful_challenges: player.successful_challenges,
            taxes_resolved: player.taxes_resolved,
            influence_removed: player.influence_removed,
        })
        .collect();
    awards_from_scores(&scored)
}

struct ScoredPlayer {
    id: PlayerId,
    surviving_bluffs: u32,
    bluffs: u32,
    successful_challenges: u32,
    taxes_resolved: u32,
    influence_removed: u32,
}

fn awards_from_scores(players: &[ScoredPlayer]) -> Vec<Award> {
    [
        award(AwardKind::MasterBluffer, players, |player| {
            (player.surviving_bluffs, player.bluffs)
        }),
        award(AwardKind::HumanLieDetector, players, |player| {
            (player.successful_challenges, 0)
        }),
        award(AwardKind::TaxCollector, players, |player| {
            (player.taxes_resolved, 0)
        }),
        award(AwardKind::ColdBlooded, players, |player| {
            (player.influence_removed, 0)
        }),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn award(
    kind: AwardKind,
    players: &[ScoredPlayer],
    score_of: impl Fn(&ScoredPlayer) -> (u32, u32),
) -> Option<Award> {
    let best = players.iter().map(&score_of).max()?;
    if best.0 == 0 {
        return None;
    }
    let mut winners: Vec<PlayerId> = players
        .iter()
        .filter(|player| score_of(player) == best)
        .map(|player| player.id.clone())
        .collect();
    winners.sort();
    Some(Award {
        kind,
        title: kind.title().to_string(),
        winners,
        score: best.0,
    })
}
