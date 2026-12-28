use coup_stateright::config::Config;
use coup_stateright::build_model;
use stateright::{Checker, Model};
use std::time::Instant;

fn run(label: &str, cfg: Config, bfs: bool) {
    let start = Instant::now();
    let model = build_model(cfg);
    if bfs {
        let checker = model.checker().threads(1).spawn_bfs().join();
        print_result(label, "BFS", start, &checker);
    } else {
        let checker = model.checker().threads(1).spawn_dfs().join();
        print_result(label, "DFS", start, &checker);
    }
}

fn print_result<C>(label: &str, strategy: &str, start: Instant, checker: &C)
where
    C: Checker<coup_stateright::RoomModel>,
{
    println!(
        "{label} {strategy} unique={} generated={} depth={} done={} ms={}",
        checker.unique_state_count(),
        checker.state_count(),
        checker.max_depth(),
        checker.is_done(),
        start.elapsed().as_millis()
    );
    for name in [
        "no_double_seat_ownership",
        "no_double_challenge_resolution",
        "idempotent_command_processing",
        "single_host_when_nonempty",
        "game_completes_with_winner",
        "reconnect_succeeds_mid_game",
        "host_failover_succeeds",
    ] {
        println!("  {name}: {}", checker.discovery(name).is_some());
    }
}

fn main() {
    let which = std::env::args().nth(1).unwrap_or_else(|| "all".into());
    match which.as_str() {
        "session-bfs" => run("session", Config::session(), true),
        "session-dfs" => run("session", Config::session(), false),
        "match-dfs" => run("match", Config::exhaustive(), false),
        "match-bfs" => run("match", Config::exhaustive(), true),
        "mutation" => run("mutation", Config::mutation(), true),
        "block" => run("block", Config::block_match(), true),
        "lossy" => run("lossy", Config::lossy_probe(), true),
        "reorder" => run("reorder", Config::reordering_probe(), true),
        "dup" => run("dup", Config::duplicating_probe(), true),
        _ => {
            run("session", Config::session(), true);
            run("session", Config::session(), false);
            run("match", Config::exhaustive(), true);
            run("match", Config::exhaustive(), false);
            run("block", Config::block_match(), true);
            run("lossy", Config::lossy_probe(), true);
            run("reorder", Config::reordering_probe(), true);
            run("dup", Config::duplicating_probe(), true);
            run("mutation", Config::mutation(), true);
        }
    }
}
