use std::net::SocketAddr;
use std::time::Instant;

use crate::client::{run_bot, BotConfig};
use crate::invariants::check_oracle;
use crate::metrics::{CampaignMetrics, GameResult};
use crate::proxy::{ChaosProxy, FaultConfig};
use crate::server::GameServer;

#[derive(Clone, Debug)]
pub struct CampaignConfig {
    pub seed: u64,
    pub games_per_count: u8,
    pub chaos: bool,
}

impl Default for CampaignConfig {
    fn default() -> Self {
        Self {
            seed: 14,
            games_per_count: 1,
            chaos: true,
        }
    }
}

pub async fn run_campaign(cfg: CampaignConfig) -> CampaignMetrics {
    let started = Instant::now();
    let mut joins = Vec::new();
    for players in 2..=6 {
        for i in 0..cfg.games_per_count {
            let game_seed = cfg.seed ^ ((players as u64) << 16) ^ ((i as u64) << 8) ^ 0xA5A5_5A5A;
            let chaos = cfg.chaos;
            joins.push(tokio::spawn(async move {
                run_one_game(players, game_seed, chaos).await
            }));
        }
    }
    let mut games = Vec::new();
    for join in joins {
        games.push(join.await.expect("game task"));
    }
    games.sort_by_key(|g| (g.players, g.seed));
    CampaignMetrics::from_games(cfg.seed, started.elapsed().as_millis() as u64, games)
}

pub async fn run_one_game(players: u8, seed: u64, chaos: bool) -> GameResult {
    let started = Instant::now();
    let server = GameServer::bind(SocketAddr::from(([127, 0, 0, 1], 0)))
        .await
        .expect("server bind");
    let faults = if chaos {
        FaultConfig::chaos(seed)
    } else {
        FaultConfig::off()
    };
    let proxy = ChaosProxy::bind(
        SocketAddr::from(([127, 0, 0, 1], 0)),
        server.ws_url(),
        faults,
    )
    .await
    .expect("proxy bind");

    let room = format!("R{players}{seed:x}");
    let mut joins = Vec::new();
    for i in 0..players {
        let cfg = BotConfig {
            url: proxy.ws_url(),
            name: format!("p{i}"),
            room: room.clone(),
            players,
            seed: seed ^ ((i as u64 + 1) * 17),
            command_timeout: std::time::Duration::from_millis(900),
            game_timeout: std::time::Duration::from_secs(240),
        };
        joins.push(tokio::spawn(run_bot(cfg)));
    }

    let mut reports = Vec::new();
    for join in joins {
        reports.push(join.await.expect("bot task"));
    }

    // Allow the last snapshot to settle, then read the oracle.
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    let oracle = server.oracle(&room).await;
    let seq = server.seq(&room).await;
    let proxy_metrics = proxy.metrics().await;
    proxy.shutdown();
    server.shutdown();

    let mut corruption = Vec::new();
    let mut reconnects = 0u64;
    let mut commands_sent = 0u64;
    let mut winners = Vec::new();
    let mut deadlocked = false;
    for report in &reports {
        reconnects += report.reconnects;
        commands_sent += report.commands_sent;
        corruption.extend(report.corruption.clone());
        if let Some(err) = &report.error {
            if err.contains("deadlock") || err.contains("timeout") {
                deadlocked = true;
            } else {
                corruption.push(err.clone());
            }
        }
        if let Some(w) = report.winner {
            winners.push(w);
        }
    }
    if let Some(game) = &oracle {
        let oracle_c = check_oracle(game);
        corruption.extend(oracle_c.reasons);
        if game.winner().is_none() {
            deadlocked = true;
        }
    } else {
        corruption.push("oracle missing game state".into());
        deadlocked = true;
    }

    winners.sort_unstable();
    winners.dedup();
    if winners.len() > 1 {
        corruption.push(format!("clients disagreed on winner: {winners:?}"));
    }
    if let (Some(game), Some(client_winner)) = (&oracle, winners.first()) {
        if game.winner() != Some(*client_winner) {
            corruption.push("client winner does not match oracle".into());
        }
    }

    let completed = oracle.as_ref().and_then(|g| g.winner()).is_some()
        && reports.iter().all(|r| r.winner.is_some())
        && !deadlocked
        && corruption.is_empty();

    GameResult {
        players,
        seed,
        completed,
        winner: oracle.as_ref().and_then(|g| g.winner()),
        deadlocked,
        corrupted: !corruption.is_empty(),
        corruption_reasons: corruption,
        duration_ms: started.elapsed().as_millis() as u64,
        turns_or_seq: seq,
        reconnects,
        commands_sent,
        faults: proxy_metrics,
    }
}
