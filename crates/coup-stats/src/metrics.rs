use crate::domain::PlayerSnapshot;
use crate::error::StatsError;
use crate::ids::PlayerId;
use crate::report::{
    BluffStats, Comeback, LiveGameReport, LivePlayerStats, PostGameGameReport, PostGamePlayerStats,
};
use crate::trace::{ClaimOutcome, GameTrace};

pub(crate) fn live_report(trace: &GameTrace) -> LiveGameReport {
    LiveGameReport {
        room_id: trace.validated.room_id.clone(),
        game_id: trace.validated.game_id.clone(),
        game_over: trace.winner.is_some(),
        winner: trace.winner.clone(),
        players: live_players(trace),
        table: trace
            .snapshots
            .last()
            .cloned()
            .unwrap_or_else(|| starting_table(trace)),
    }
}

pub(crate) fn post_game_report(trace: &GameTrace) -> Result<PostGameGameReport, StatsError> {
    let winner = trace.winner.clone().ok_or(StatsError::GameNotOver)?;
    if !trace.hands_complete {
        return Err(StatsError::IncompleteAuthoritativeLog("cards_dealt"));
    }
    if trace
        .claims
        .iter()
        .any(|claim| claim.held_claimed_role.is_none())
    {
        return Err(StatsError::IncompleteAuthoritativeLog(
            "hand truth for every claim",
        ));
    }

    let live_players = live_players(trace);
    let mut players = Vec::with_capacity(live_players.len());
    for live in live_players {
        let bluff = bluff_stats(trace, &live.player);
        players.push(PostGamePlayerStats { live, bluff });
    }

    Ok(PostGameGameReport {
        room_id: trace.validated.room_id.clone(),
        game_id: trace.validated.game_id.clone(),
        winner: winner.clone(),
        biggest_comeback: biggest_comeback(trace, &winner),
        awards: crate::awards::game_awards(&players),
        players,
    })
}

fn live_players(trace: &GameTrace) -> Vec<LivePlayerStats> {
    trace
        .seats
        .iter()
        .map(|seat| {
            let counters = trace
                .players
                .get(&seat.id)
                .expect("validated seats are present in reconstructed counters");
            LivePlayerStats {
                player: seat.id.clone(),
                name: counters.name.clone(),
                actions: counters.actions,
                claims: counters.claims,
                challenges_made: counters.challenges_made,
                successful_challenges: counters.successful_challenges,
                failed_challenges: counters.failed_challenges,
                taxes_declared: counters.taxes_declared,
                taxes_resolved: counters.taxes_resolved,
                assassinations_declared: counters.assassinations_declared,
                coups_declared: counters.coups_declared,
                influence_removed: counters.influence_removed,
                coins: counters.coins,
                influence: counters.influence,
                eliminated: counters.eliminated,
            }
        })
        .collect()
}

fn bluff_stats(trace: &GameTrace, player: &PlayerId) -> BluffStats {
    let mut claims = 0;
    let mut bluffs = 0;
    let mut surviving_bluffs = 0;
    let mut caught_bluffs = 0;

    for claim in trace
        .claims
        .iter()
        .filter(|claim| claim.claimant == *player)
    {
        claims += 1;
        let was_bluff = !claim.held_claimed_role.unwrap_or(true);
        if was_bluff {
            bluffs += 1;
            if claim.outcome.survived() {
                surviving_bluffs += 1;
            } else if claim.outcome == ClaimOutcome::Conceded {
                caught_bluffs += 1;
            }
        }
    }

    BluffStats {
        claims,
        bluffs,
        surviving_bluffs,
        caught_bluffs,
        bluff_frequency: ratio(bluffs, claims),
        bluff_survival_rate: ratio(surviving_bluffs, bluffs),
    }
}

pub(crate) fn biggest_comeback(trace: &GameTrace, winner: &PlayerId) -> Comeback {
    let mut max_deficit = 0;
    for snapshot in &trace.snapshots {
        let Some(winner_standing) = snapshot.iter().find(|player| player.id == *winner) else {
            continue;
        };
        let best_other = snapshot
            .iter()
            .filter(|player| player.id != *winner)
            .map(PlayerSnapshot::standing_score)
            .max()
            .unwrap_or(0);
        let deficit = best_other - winner_standing.standing_score();
        if deficit > max_deficit {
            max_deficit = deficit;
        }
    }
    Comeback {
        player: winner.clone(),
        deficit: max_deficit,
    }
}

pub(crate) fn ratio(numerator: u32, denominator: u32) -> f64 {
    if denominator == 0 {
        0.0
    } else {
        f64::from(numerator) / f64::from(denominator)
    }
}

fn starting_table(trace: &GameTrace) -> Vec<PlayerSnapshot> {
    trace
        .seats
        .iter()
        .map(|seat| PlayerSnapshot {
            id: seat.id.clone(),
            name: seat.name.clone(),
            coins: seat.coins,
            influence: seat.influence,
            eliminated: false,
        })
        .collect()
}
