use crate::analyze::{analyze_game_live, analyze_game_post_game};
use crate::awards::session_awards;
use crate::error::{invalid_log, StatsError};
use crate::ids::PlayerId;
use crate::metrics::ratio;
use crate::report::{
    Comeback, LiveSessionPlayerStats, LiveSessionReport, PostGameSessionPlayerStats,
    PostGameSessionReport, RoomSession,
};
use std::collections::BTreeMap;

pub fn analyze_session_live(session: &RoomSession) -> Result<LiveSessionReport, StatsError> {
    if session.games.is_empty() {
        return Err(invalid_log("room session has no games"));
    }

    let mut games = Vec::with_capacity(session.games.len());
    for log in &session.games {
        let report = analyze_game_live(log)?;
        if report.room_id != session.room_id {
            return Err(invalid_log("game room_id does not match the session"));
        }
        games.push(report);
    }

    let mut players: BTreeMap<PlayerId, LiveSessionPlayerStats> = BTreeMap::new();
    for game in &games {
        for player in &game.players {
            let entry =
                players
                    .entry(player.player.clone())
                    .or_insert_with(|| LiveSessionPlayerStats {
                        player: player.player.clone(),
                        name: player.name.clone(),
                        games_played: 0,
                        wins: 0,
                        claims: 0,
                        successful_challenges: 0,
                        failed_challenges: 0,
                        taxes_resolved: 0,
                        influence_removed: 0,
                    });
            entry.games_played += 1;
            if game.winner.as_ref() == Some(&player.player) {
                entry.wins += 1;
            }
            entry.claims += player.claims;
            entry.successful_challenges += player.successful_challenges;
            entry.failed_challenges += player.failed_challenges;
            entry.taxes_resolved += player.taxes_resolved;
            entry.influence_removed += player.influence_removed;
        }
    }

    Ok(LiveSessionReport {
        room_id: session.room_id.clone(),
        games,
        players: players.into_values().collect(),
    })
}

pub fn analyze_session_post_game(
    session: &RoomSession,
) -> Result<PostGameSessionReport, StatsError> {
    if session.games.is_empty() {
        return Err(invalid_log("room session has no games"));
    }

    let mut games = Vec::with_capacity(session.games.len());
    for log in &session.games {
        let report = analyze_game_post_game(log)?;
        if report.room_id != session.room_id {
            return Err(invalid_log("game room_id does not match the session"));
        }
        games.push(report);
    }

    let mut players: BTreeMap<PlayerId, PostGameSessionPlayerStats> = BTreeMap::new();
    let mut biggest = Comeback {
        player: games[0].winner.clone(),
        deficit: -1,
    };

    for game in &games {
        if game.biggest_comeback.deficit > biggest.deficit {
            biggest = game.biggest_comeback.clone();
        }
        for player in &game.players {
            let entry = players
                .entry(player.live.player.clone())
                .or_insert_with(|| PostGameSessionPlayerStats {
                    player: player.live.player.clone(),
                    name: player.live.name.clone(),
                    games_played: 0,
                    wins: 0,
                    claims: 0,
                    bluffs: 0,
                    surviving_bluffs: 0,
                    bluff_frequency: 0.0,
                    bluff_survival_rate: 0.0,
                    successful_challenges: 0,
                    failed_challenges: 0,
                    taxes_resolved: 0,
                    influence_removed: 0,
                });
            entry.games_played += 1;
            if game.winner == player.live.player {
                entry.wins += 1;
            }
            entry.claims += player.bluff.claims;
            entry.bluffs += player.bluff.bluffs;
            entry.surviving_bluffs += player.bluff.surviving_bluffs;
            entry.successful_challenges += player.live.successful_challenges;
            entry.failed_challenges += player.live.failed_challenges;
            entry.taxes_resolved += player.live.taxes_resolved;
            entry.influence_removed += player.live.influence_removed;
        }
    }

    let mut player_stats: Vec<_> = players.into_values().collect();
    for player in &mut player_stats {
        player.bluff_frequency = ratio(player.bluffs, player.claims);
        player.bluff_survival_rate = ratio(player.surviving_bluffs, player.bluffs);
    }

    Ok(PostGameSessionReport {
        room_id: session.room_id.clone(),
        awards: session_awards(&player_stats),
        biggest_comeback: biggest,
        games,
        players: player_stats,
    })
}
