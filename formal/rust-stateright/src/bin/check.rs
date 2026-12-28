//! Run the exhaustive checker and print unique-state counts for REPORT.md.

use coup_stateright::config::{Config, Guards};
use coup_stateright::{build_model, ALWAYS_PROPERTIES, SOMETIMES_PROPERTIES};
use stateright::{Checker, Model};
use std::env;
use std::time::Instant;

fn threads() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
}

fn run(label: &str, cfg: Config, bfs: bool) {
    let model = build_model(cfg);
    let start = Instant::now();
    if bfs {
        let checker = model.checker().threads(threads()).spawn_bfs().join();
        report(label, "BFS", start, &checker);
    } else {
        let checker = model.checker().threads(threads()).spawn_dfs().join();
        report(label, "DFS", start, &checker);
    }
}

fn report<C>(label: &str, strategy: &str, start: Instant, checker: &C)
where
    C: Checker<coup_stateright::RoomModel>,
{
    let elapsed = start.elapsed();
    println!("== {label} {strategy} ==");
    println!("unique_states={}", checker.unique_state_count());
    println!("generated_states={}", checker.state_count());
    println!("max_depth={}", checker.max_depth());
    println!("elapsed_ms={}", elapsed.as_millis());
    for name in ALWAYS_PROPERTIES {
        let violated = checker.discovery(name).is_some();
        println!(
            "always {name}: {}",
            if violated { "COUNTEREXAMPLE" } else { "holds" }
        );
    }
    for name in SOMETIMES_PROPERTIES {
        let found = checker.discovery(name).is_some();
        println!(
            "sometimes {name}: {}",
            if found { "reachable" } else { "NOT FOUND" }
        );
    }
}

fn main() {
    let mode = env::args().nth(1).unwrap_or_else(|| "all".to_string());
    match mode.as_str() {
        "session-bfs" => run("session", Config::session(), true),
        "session-dfs" => run("session", Config::session(), false),
        "bfs" => run("match", Config::exhaustive(), true),
        "dfs" => run("match", Config::exhaustive(), false),
        "mutation-dedup" => run(
            "mutation-dedup",
            Config::mutation().with_guards(Guards::without_dedup()),
            true,
        ),
        "mutation-resolution" => run(
            "mutation-resolution",
            Config::mutation().with_guards(Guards::without_single_resolution()),
            true,
        ),
        _ => {
            run("session", Config::session(), true);
            run("session", Config::session(), false);
            run("match", Config::exhaustive(), true);
            run("match", Config::exhaustive(), false);
            run(
                "mutation-dedup",
                Config::mutation().with_guards(Guards::without_dedup()),
                true,
            );
            run(
                "mutation-resolution",
                Config::mutation().with_guards(Guards::without_single_resolution()),
                true,
            );
        }
    }
}
