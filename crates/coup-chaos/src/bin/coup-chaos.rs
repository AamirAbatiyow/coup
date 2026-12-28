use std::env;
use std::net::SocketAddr;
use std::process::ExitCode;

use coup_chaos::harness::{run_campaign, CampaignConfig};
use coup_chaos::proxy::{ChaosProxy, FaultConfig};

#[tokio::main]
async fn main() -> ExitCode {
    let mut args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("usage: coup-chaos campaign [--seed N] [--games-per-count N] [--no-chaos]");
        eprintln!("       coup-chaos proxy --listen ADDR --upstream URL [--seed N]");
        return ExitCode::from(2);
    }
    let cmd = args.remove(0);
    match cmd.as_str() {
        "campaign" => run_campaign_cmd(args).await,
        "proxy" => run_proxy_cmd(args).await,
        other => {
            eprintln!("unknown command {other}");
            ExitCode::from(2)
        }
    }
}

async fn run_campaign_cmd(args: Vec<String>) -> ExitCode {
    let mut cfg = CampaignConfig::default();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--seed" => {
                cfg.seed = args
                    .get(i + 1)
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(cfg.seed);
                i += 2;
            }
            "--games-per-count" => {
                cfg.games_per_count = args
                    .get(i + 1)
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(cfg.games_per_count);
                i += 2;
            }
            "--no-chaos" => {
                cfg.chaos = false;
                i += 1;
            }
            other => {
                eprintln!("unknown flag {other}");
                return ExitCode::from(2);
            }
        }
    }
    let metrics = run_campaign(cfg).await;
    print!("{}", metrics.render());
    if let Ok(json) = serde_json::to_string_pretty(&metrics) {
        let _ = std::fs::create_dir_all("target");
        let _ = std::fs::write("target/chaos-metrics.json", json);
    }
    if metrics.passed() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

async fn run_proxy_cmd(args: Vec<String>) -> ExitCode {
    let mut listen: SocketAddr = "127.0.0.1:9001".parse().unwrap();
    let mut upstream = "ws://127.0.0.1:9000".to_string();
    let mut seed = 14u64;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--listen" => {
                listen = args
                    .get(i + 1)
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(listen);
                i += 2;
            }
            "--upstream" => {
                upstream = args.get(i + 1).cloned().unwrap_or(upstream);
                i += 2;
            }
            "--seed" => {
                seed = args.get(i + 1).and_then(|s| s.parse().ok()).unwrap_or(seed);
                i += 2;
            }
            other => {
                eprintln!("unknown flag {other}");
                return ExitCode::from(2);
            }
        }
    }
    match ChaosProxy::bind(listen, upstream, FaultConfig::chaos(seed)).await {
        Ok(proxy) => {
            println!(
                "chaos proxy listening on {} -> {}",
                proxy.ws_url(),
                proxy.upstream
            );
            tokio::signal::ctrl_c().await.ok();
            proxy.shutdown();
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(1)
        }
    }
}
