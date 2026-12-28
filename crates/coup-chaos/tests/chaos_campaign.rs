use coup_chaos::harness::{run_campaign, run_one_game, CampaignConfig};

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn clean_two_player_game_completes_without_faults() {
    let result = run_one_game(2, 21, false).await;
    assert!(
        result.completed,
        "clean game failed: deadlocked={} corrupted={} reasons={:?} winner={:?}",
        result.deadlocked, result.corrupted, result.corruption_reasons, result.winner
    );
    assert!(!result.deadlocked);
    assert!(!result.corrupted);
    assert_eq!(result.faults.frames_dropped, 0);
    assert_eq!(result.faults.disconnects, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chaos_campaign_two_to_six_players_completes_cleanly() {
    let metrics = run_campaign(CampaignConfig {
        seed: 14,
        games_per_count: 1,
        chaos: true,
    })
    .await;
    println!("{}", metrics.render());
    let _ = std::fs::create_dir_all("target");
    if let Ok(json) = serde_json::to_string_pretty(&metrics) {
        let _ = std::fs::write("target/chaos-metrics.json", json);
    }

    assert_eq!(metrics.player_counts, vec![2, 3, 4, 5, 6]);
    assert_eq!(metrics.games_started, 5);
    assert_eq!(
        metrics.games_deadlocked,
        0,
        "deadlocks: {}",
        metrics.render()
    );
    assert_eq!(
        metrics.games_corrupted,
        0,
        "corruption: {}",
        metrics.render()
    );
    assert_eq!(
        metrics.games_completed,
        metrics.games_started,
        "incomplete games: {}",
        metrics.render()
    );
    assert_eq!(metrics.completion_rate, 1.0);
    assert!(
        metrics.faults.frames_dropped > 0,
        "campaign injected no packet drops"
    );
    assert!(
        metrics.faults.frames_delayed > 0,
        "campaign injected no latency jitter"
    );
    assert!(metrics.faults.delay_ms_min >= 50);
    assert!(metrics.faults.delay_ms_max <= 300);
    assert!(
        metrics.faults.frames_duplicated > 0,
        "campaign injected no duplicate frames"
    );
    assert!(
        metrics.faults.disconnects > 0,
        "campaign injected no mid-turn disconnects"
    );
    assert!(
        metrics.faults.burst_reconnect_closes > 0 || metrics.games.iter().any(|g| g.reconnects > 0),
        "campaign injected no burst reconnects"
    );
    assert!(metrics.passed());
}
