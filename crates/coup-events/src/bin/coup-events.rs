use std::env;
use std::fs;
use std::process;

use coup_events::{
    export_regression_test, fold, play_random_game, shrink_trace, Debugger, EventLog, Failure,
    FailureKind, PhaseKind, Trace,
};

fn main() {
    if let Err(err) = run(env::args().skip(1).collect()) {
        eprintln!("{err}");
        process::exit(1);
    }
}

fn run(args: Vec<String>) -> Result<(), String> {
    let Some(cmd) = args.first().map(String::as_str) else {
        return Err(usage());
    };
    match cmd {
        "verify" => {
            let games = flag(&args, "--games")
                .unwrap_or("10000")
                .parse::<u64>()
                .map_err(|e| e.to_string())?;
            verify(games)
        }
        "play" => {
            let seed = flag(&args, "--seed")
                .unwrap_or("1")
                .parse::<u64>()
                .map_err(|e| e.to_string())?;
            let played = play_random_game(seed).map_err(|e| e.to_string())?;
            let json = played.session.log().to_json().map_err(|e| e.to_string())?;
            if let Some(path) = flag(&args, "--out") {
                fs::write(path, json).map_err(|e| e.to_string())?;
            } else {
                println!("{json}");
            }
            Ok(())
        }
        "inspect" => inspect(&args),
        "export-repro" => export_repro(&args),
        _ => Err(usage()),
    }
}

fn verify(games: u64) -> Result<(), String> {
    let mut events = 0usize;
    for seed in 0..games {
        let played = play_random_game(seed).map_err(|e| format!("seed {seed}: {e}"))?;
        let live = played.session.state();
        let folded =
            fold(&played.session.log().events()).map_err(|e| format!("seed {seed}: {e}"))?;
        if live != &folded {
            return Err(format!("seed {seed}: fold-equivalence failed"));
        }
        events += played.session.log().len();
    }
    println!("fold-equivalence ok: {games} games, {events} events");
    Ok(())
}

fn inspect(args: &[String]) -> Result<(), String> {
    let path = flag(args, "--log").ok_or_else(|| "--log is required".to_string())?;
    let raw = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let log = EventLog::from_json(&raw).map_err(|e| e.to_string())?;
    let debugger = Debugger::new(&log);
    let inspection = if let Some(seq) = flag(args, "--event") {
        debugger
            .at_event(seq.parse().map_err(|e| format!("{e}"))?)
            .map_err(|e| e.to_string())?
    } else if let Some(turn) = flag(args, "--turn") {
        let turn: u32 = turn.parse().map_err(|e| format!("{e}"))?;
        if let Some(phase) = flag(args, "--phase") {
            let kind = PhaseKind::parse(phase).ok_or_else(|| format!("unknown phase {phase}"))?;
            debugger.at_phase(turn, kind).map_err(|e| e.to_string())?
        } else {
            debugger.at_turn(turn).map_err(|e| e.to_string())?
        }
    } else {
        debugger.latest().map_err(|e| e.to_string())?
    };
    println!(
        "{}",
        serde_json::to_string_pretty(&inspection).map_err(|e| e.to_string())?
    );
    Ok(())
}

fn export_repro(args: &[String]) -> Result<(), String> {
    let out = flag(args, "--out").ok_or_else(|| "--out is required".to_string())?;
    let trace = if let Some(path) = flag(args, "--trace") {
        let raw = fs::read_to_string(path).map_err(|e| e.to_string())?;
        Trace::from_json(&raw).map_err(|e| e.to_string())?
    } else if let Some(path) = flag(args, "--log") {
        let raw = fs::read_to_string(path).map_err(|e| e.to_string())?;
        let log = EventLog::from_json(&raw).map_err(|e| e.to_string())?;
        let seed = flag(args, "--seed").unwrap_or("0").parse().unwrap_or(0);
        Trace {
            seed,
            player_count: 0,
            commands: Vec::new(),
            events: log.events(),
            failure: Failure {
                kind: FailureKind::Crash,
                message: flag(args, "--message")
                    .unwrap_or("exported from event log")
                    .to_string(),
                seq: flag(args, "--fail-seq").and_then(|s| s.parse().ok()),
            },
        }
    } else {
        return Err("--trace or --log is required".into());
    };
    let shrunk = if trace.commands.is_empty() {
        trace
    } else {
        shrink_trace(&trace)
    };
    let test = export_regression_test(&shrunk, "repro_exported_trace");
    fs::write(out, test).map_err(|e| e.to_string())?;
    Ok(())
}

fn flag<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.windows(2)
        .find(|w| w[0] == name)
        .map(|w| w[1].as_str())
}

fn usage() -> String {
    "usage:
  coup-events verify [--games N]
  coup-events play --seed N [--out log.json]
  coup-events inspect --log log.json [--event N | --turn T [--phase KIND]]
  coup-events export-repro --trace trace.json --out repro.rs
  coup-events export-repro --log log.json --out repro.rs"
        .into()
}
