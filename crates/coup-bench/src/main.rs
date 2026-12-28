mod checks;
mod client;
mod stats;

use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{anyhow, Context};
use clap::{Parser, Subcommand};
use serde::Serialize;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::Mutex;

use coup_core::view::PhaseView;
use coup_core::{policy, ClientMsg, Codec, ServerMsg};

use crate::checks::{check_view, CheckCounts};
use crate::client::Client;
use crate::stats::{merge_reports, Latencies, LatencyReport};

#[derive(Parser, Debug)]
#[command(name = "coup-bench")]
struct Args {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand, Debug)]
enum Cmd {
    Ping(RunArgs),
    Load(RunArgs),
    Soak(RunArgs),
    Mem(RunArgs),
    Suite(RunArgs),
    Compare(RunArgs),
    Codec(CodecArgs),
}

#[derive(Parser, Debug, Clone)]
struct CodecArgs {
    #[arg(long, default_value_t = 20000)]
    iters: u32,
}

#[derive(Parser, Debug, Clone)]
struct RunArgs {
    #[arg(long)]
    url: Option<String>,
    #[arg(long, default_value = "bin/coup-server")]
    server_bin: PathBuf,
    #[arg(long, default_value_t = true)]
    spawn: bool,
    #[arg(long, default_value = "per-room")]
    lock: String,
    #[arg(long, default_value = "json")]
    codec: String,
    #[arg(long, default_value_t = 500)]
    rooms: usize,
    #[arg(long, default_value_t = 4)]
    players: u8,
    #[arg(long, default_value_t = 2000)]
    clients: usize,
    #[arg(long, default_value_t = 8)]
    seconds: u64,
    #[arg(long, default_value_t = 32)]
    ramp: usize,
    #[arg(long, default_value = "bench-out")]
    out: PathBuf,
    #[arg(long, default_value_t = false)]
    challenge: bool,
}

struct ServerProc {
    child: Child,
    http: String,
    ws_base: String,
}

#[derive(Serialize)]
struct SuiteReport {
    host: HostInfo,
    ping: PingReport,
    load: LoadReport,
    memory: MemReport,
    soak: LoadReport,
}

#[derive(Serialize)]
struct HostInfo {
    nproc: usize,
    loadavg: String,
    rustc: String,
    lock: String,
    codec: String,
}

#[derive(Serialize)]
struct PingReport {
    clients: usize,
    seconds: u64,
    errors: u64,
    latency: LatencyReport,
    pings_per_sec: f64,
}

#[derive(Serialize, Clone)]
struct LoadReport {
    rooms: usize,
    players: u8,
    clients: usize,
    seconds: u64,
    actions: u64,
    actions_per_sec: f64,
    games_finished: u64,
    errors: u64,
    latency: LatencyReport,
    checks: CheckCounts,
    rss_kb_start: u64,
    rss_kb_end: u64,
}

#[derive(Serialize)]
struct MemReport {
    rooms: usize,
    clients: usize,
    rss_idle_kb: u64,
    rss_loaded_kb: u64,
    rss_delta_kb: u64,
    bytes_per_room: u64,
    bytes_per_client: u64,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn")),
        )
        .init();
    let args = Args::parse();
    match args.cmd {
        Cmd::Ping(a) => {
            let clients = a.clients;
            let seconds = a.seconds;
            let ramp = a.ramp;
            let report = with_server(&a, move |url, _http, codec| async move {
                run_ping(&url, codec, clients, seconds, ramp).await
            })
            .await?;
            print_json(&report)?;
        }
        Cmd::Load(a) => {
            let args = a.clone();
            let report = with_server(&a, move |url, http, codec| async move {
                run_load(&url, &http, codec, &args, false).await
            })
            .await?;
            print_json(&report)?;
            fail_if_broken(&report)?;
        }
        Cmd::Soak(a) => {
            let args = a.clone();
            let report = with_server(&a, move |url, http, codec| async move {
                run_load(&url, &http, codec, &args, true).await
            })
            .await?;
            print_json(&report)?;
            fail_if_broken(&report)?;
        }
        Cmd::Mem(a) => {
            let args = a.clone();
            let report = with_server(&a, move |url, http, codec| async move {
                run_mem(&url, &http, codec, &args).await
            })
            .await?;
            print_json(&report)?;
        }
        Cmd::Suite(a) => {
            std::fs::create_dir_all(&a.out)?;
            let report = run_suite(&a).await?;
            let path = a.out.join("suite.json");
            std::fs::write(&path, serde_json::to_vec_pretty(&report)?)?;
            print_json(&report)?;
            eprintln!("wrote {}", path.display());
            fail_if_broken(&report.load)?;
            fail_if_broken(&report.soak)?;
        }
        Cmd::Codec(a) => {
            let report = run_codec_bench(a.iters)?;
            print_json(&report)?;
        }
        Cmd::Compare(a) => {
            std::fs::create_dir_all(&a.out)?;
            let mut baseline = a.clone();
            baseline.lock = "global".into();
            baseline.codec = "json".into();
            let mut tuned = a.clone();
            tuned.lock = "per-room".into();
            tuned.codec = "bin".into();
            let before = run_suite(&baseline).await?;
            let after = run_suite(&tuned).await?;
            let path_b = a.out.join("baseline.json");
            let path_a = a.out.join("tuned.json");
            std::fs::write(&path_b, serde_json::to_vec_pretty(&before)?)?;
            std::fs::write(&path_a, serde_json::to_vec_pretty(&after)?)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "baseline": before,
                    "tuned": after
                }))?
            );
            fail_if_broken(&before.load)?;
            fail_if_broken(&after.load)?;
        }
    }
    Ok(())
}

async fn with_server<T, F, Fut>(args: &RunArgs, f: F) -> anyhow::Result<T>
where
    F: FnOnce(String, String, Codec) -> Fut,
    Fut: std::future::Future<Output = anyhow::Result<T>>,
{
    let codec = Codec::parse(&args.codec);
    if let Some(url) = &args.url {
        let http = ws_to_http(url);
        return f(url.clone(), http, codec).await;
    }
    let mut server = spawn_server(args).await?;
    let url = format!("{}/ws?codec={}", server.ws_base, codec.as_str());
    let result = f(url, server.http.clone(), codec).await;
    let _ = server.child.kill().await;
    result
}

async fn spawn_server(args: &RunArgs) -> anyhow::Result<ServerProc> {
    let bin = resolve_server_bin(&args.server_bin)?;
    let mut child = Command::new(&bin)
        .arg("--bind")
        .arg("127.0.0.1:0")
        .arg("--lock")
        .arg(&args.lock)
        .arg("--codec")
        .arg(&args.codec)
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .kill_on_drop(true)
        .spawn()
        .with_context(|| format!("spawn {}", bin.display()))?;
    let stdout = child.stdout.take().context("server stdout")?;
    let mut lines = BufReader::new(stdout).lines();
    let line = tokio::time::timeout(Duration::from_secs(10), lines.next_line())
        .await
        .map_err(|_| anyhow!("server start timeout"))??
        .ok_or_else(|| anyhow!("server exited"))?;
    let addr = line
        .strip_prefix("LISTEN ")
        .ok_or_else(|| anyhow!("unexpected server banner: {line}"))?;
    Ok(ServerProc {
        child,
        http: format!("http://{addr}"),
        ws_base: format!("ws://{addr}"),
    })
}

fn resolve_server_bin(hint: &PathBuf) -> anyhow::Result<PathBuf> {
    if hint.exists() {
        return Ok(hint.clone());
    }
    let mut candidates = vec![
        PathBuf::from("target/release/coup-server"),
        PathBuf::from("target/debug/coup-server"),
    ];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.insert(0, dir.join("coup-server"));
        }
    }
    candidates
        .into_iter()
        .find(|p| p.exists())
        .ok_or_else(|| anyhow!("coup-server binary not found; build it first"))
}

fn ws_to_http(url: &str) -> String {
    url.replace("ws://", "http://")
        .replace("wss://", "https://")
        .split("/ws")
        .next()
        .unwrap_or(url)
        .to_string()
}

async fn run_suite(args: &RunArgs) -> anyhow::Result<SuiteReport> {
    let codec = Codec::parse(&args.codec);
    let mut server = if args.url.is_none() {
        Some(spawn_server(args).await?)
    } else {
        None
    };
    let (ws_url, http) = if let Some(s) = &server {
        (
            format!("{}/ws?codec={}", s.ws_base, codec.as_str()),
            s.http.clone(),
        )
    } else {
        let url = args.url.clone().unwrap();
        (url.clone(), ws_to_http(&url))
    };

    let ping_clients = args.clients.max(args.rooms * args.players as usize);
    let ping = run_ping(&ws_url, codec, ping_clients, args.seconds.min(6), args.ramp).await?;
    let memory = run_mem(&ws_url, &http, codec, args).await?;
    let load = run_load(&ws_url, &http, codec, args, false).await?;
    let mut soak_args = args.clone();
    soak_args.seconds = args.seconds.max(12);
    soak_args.rooms = args.rooms.min(250).max(50);
    let soak = run_load(&ws_url, &http, codec, &soak_args, true).await?;

    if let Some(s) = server.as_mut() {
        let _ = s.child.kill().await;
    }

    Ok(SuiteReport {
        host: HostInfo {
            nproc: std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(1),
            loadavg: std::fs::read_to_string("/proc/loadavg")
                .unwrap_or_default()
                .trim()
                .to_string(),
            rustc: rustc_version(),
            lock: args.lock.clone(),
            codec: args.codec.clone(),
        },
        ping,
        load,
        memory,
        soak,
    })
}

async fn run_ping(
    url: &str,
    codec: Codec,
    clients: usize,
    seconds: u64,
    ramp: usize,
) -> anyhow::Result<PingReport> {
    let errors = Arc::new(Mutex::new(0u64));
    let parts = Arc::new(Mutex::new(Vec::new()));
    let deadline = Instant::now() + Duration::from_secs(seconds);
    let start = Instant::now();
    let mut handles = Vec::new();
    for i in 0..clients {
        if ramp > 0 && i > 0 && i % ramp == 0 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let url = url.to_string();
        let errors = errors.clone();
        let parts = parts.clone();
        handles.push(tokio::spawn(async move {
            let mut local = Latencies::new();
            match Client::connect(&url, codec).await {
                Ok(mut c) => {
                    let mut nonce = 1u64;
                    while Instant::now() < deadline {
                        match c.ping_rtt(nonce).await {
                            Ok(rtt) => local.record_us(rtt.as_micros() as u64),
                            Err(_) => {
                                *errors.lock().await += 1;
                                break;
                            }
                        }
                        nonce += 1;
                    }
                }
                Err(_) => {
                    *errors.lock().await += 1;
                }
            }
            parts.lock().await.push(local);
        }));
    }
    for h in handles {
        let _ = h.await;
    }
    let collected: Vec<Latencies> = parts.lock().await.drain(..).collect();
    let latency = merge_reports(collected);
    let elapsed = start.elapsed().as_secs_f64().max(0.001);
    let error_n = *errors.lock().await;
    Ok(PingReport {
        clients,
        seconds,
        errors: error_n,
        pings_per_sec: latency.samples as f64 / elapsed,
        latency,
    })
}

async fn run_load(
    url: &str,
    http: &str,
    codec: Codec,
    args: &RunArgs,
    soak: bool,
) -> anyhow::Result<LoadReport> {
    let rss_start = fetch_rss(http).await.unwrap_or(0);
    let rooms = args.rooms;
    let players = args.players;
    let deadline = Instant::now() + Duration::from_secs(args.seconds);
    let errors = Arc::new(Mutex::new(0u64));
    let actions = Arc::new(Mutex::new(0u64));
    let finished = Arc::new(Mutex::new(0u64));
    let checks = Arc::new(Mutex::new(CheckCounts::default()));
    let parts = Arc::new(Mutex::new(Vec::new()));
    let start = Instant::now();
    let mut handles = Vec::new();

    for r in 0..rooms {
        if args.ramp > 0 && r > 0 && r % args.ramp == 0 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let url = url.to_string();
        let errors = errors.clone();
        let actions = actions.clone();
        let finished = finished.clone();
        let checks = checks.clone();
        let parts = parts.clone();
        let challenge = args.challenge;
        handles.push(tokio::spawn(async move {
            match play_room(
                &url,
                codec,
                r,
                players,
                deadline,
                soak,
                challenge,
                errors.clone(),
                actions,
                finished,
                checks,
            )
            .await
            {
                Ok(lat) => parts.lock().await.push(lat),
                Err(_) => {
                    *errors.lock().await += 1;
                }
            }
        }));
    }
    for h in handles {
        let _ = h.await;
    }
    let elapsed = start.elapsed().as_secs_f64().max(0.001);
    let actions_n = *actions.lock().await;
    let finished_n = *finished.lock().await;
    let error_n = *errors.lock().await;
    let collected: Vec<Latencies> = parts.lock().await.drain(..).collect();
    let check_counts = checks.lock().await.clone();
    let rss_end = fetch_rss(http).await.unwrap_or(0);
    Ok(LoadReport {
        rooms,
        players,
        clients: rooms * players as usize,
        seconds: args.seconds,
        actions: actions_n,
        actions_per_sec: actions_n as f64 / elapsed,
        games_finished: finished_n,
        errors: error_n,
        latency: merge_reports(collected),
        checks: check_counts,
        rss_kb_start: rss_start,
        rss_kb_end: rss_end,
    })
}

async fn play_room(
    url: &str,
    codec: Codec,
    room_idx: usize,
    players: u8,
    deadline: Instant,
    soak: bool,
    challenge: bool,
    errors: Arc<Mutex<u64>>,
    actions: Arc<Mutex<u64>>,
    finished: Arc<Mutex<u64>>,
    checks: Arc<Mutex<CheckCounts>>,
) -> anyhow::Result<Latencies> {
    let room = format!("r{room_idx:04}");
    let mut clients = Vec::new();
    for _ in 0..players {
        clients.push(Client::connect(url, codec).await?);
    }
    clients[0]
        .send(&ClientMsg::Create {
            name: "p0".into(),
            room: room.clone(),
            seats: players,
            seed: 1000 + room_idx as u64,
        })
        .await?;
    wait_hello(&mut clients[0]).await?;
    for i in 1..players as usize {
        clients[i]
            .send(&ClientMsg::Join {
                name: format!("p{i}"),
                room: room.clone(),
            })
            .await?;
        wait_hello(&mut clients[i]).await?;
    }
    wait_full_lobby(&mut clients[0], players).await?;
    clients[0].send(&ClientMsg::Start).await?;

    let mut views: Vec<Option<coup_core::PlayerView>> = vec![None; players as usize];
    let mut last_seq: Vec<Option<u64>> = vec![None; players as usize];
    for i in 0..players as usize {
        let view = wait_state(&mut clients[i], &mut last_seq[i], &checks).await?;
        views[i] = Some(view);
    }

    let mut lat = Latencies::new();
    loop {
        if Instant::now() >= deadline {
            break;
        }
        let mut actor = None;
        for (i, view) in views.iter().enumerate() {
            if let Some(v) = view {
                if !v.legal.is_empty() {
                    actor = Some(i);
                    break;
                }
            }
        }
        let Some(i) = actor else {
            let over = views.iter().all(|v| {
                v.as_ref()
                    .map(|v| matches!(v.phase, PhaseView::GameOver { .. }))
                    .unwrap_or(false)
            });
            if over {
                *finished.lock().await += 1;
                if soak && Instant::now() < deadline {
                    clients[0].send(&ClientMsg::Start).await?;
                    for j in 0..players as usize {
                        last_seq[j] = None;
                        let view = wait_state(&mut clients[j], &mut last_seq[j], &checks).await?;
                        views[j] = Some(view);
                    }
                    continue;
                }
            }
            break;
        };
        let view = views[i].as_ref().unwrap();
        let Some(cmd) = policy::choose(view, challenge) else {
            break;
        };
        let t0 = Instant::now();
        if let Err(err) = clients[i].send(&ClientMsg::Cmd { cmd }).await {
            *errors.lock().await += 1;
            return Err(err);
        }
        let new_view = match wait_state(&mut clients[i], &mut last_seq[i], &checks).await {
            Ok(v) => v,
            Err(err) => {
                *errors.lock().await += 1;
                return Err(err);
            }
        };
        lat.record_us(t0.elapsed().as_micros() as u64);
        let target_seq = new_view.seq;
        views[i] = Some(new_view);
        *actions.lock().await += 1;
        for j in 0..players as usize {
            if j == i {
                continue;
            }
            loop {
                if last_seq[j] == Some(target_seq) {
                    break;
                }
                match wait_state(&mut clients[j], &mut last_seq[j], &checks).await {
                    Ok(v) => views[j] = Some(v),
                    Err(err) => {
                        *errors.lock().await += 1;
                        return Err(err);
                    }
                }
            }
        }
    }
    Ok(lat)
}

async fn wait_hello(client: &mut Client) -> anyhow::Result<u8> {
    loop {
        let (msg, _) = client.recv_timeout(Duration::from_secs(5)).await?;
        match msg {
            ServerMsg::Hello { player, .. } => return Ok(player),
            ServerMsg::Err { msg } => anyhow::bail!(msg),
            _ => continue,
        }
    }
}

async fn wait_full_lobby(client: &mut Client, seats: u8) -> anyhow::Result<()> {
    loop {
        let (msg, _) = client.recv_timeout(Duration::from_secs(5)).await?;
        match msg {
            ServerMsg::Lobby { seated, .. } if seated == seats => return Ok(()),
            ServerMsg::Err { msg } => anyhow::bail!(msg),
            _ => continue,
        }
    }
}

async fn wait_state(
    client: &mut Client,
    last_seq: &mut Option<u64>,
    checks: &Arc<Mutex<CheckCounts>>,
) -> anyhow::Result<coup_core::PlayerView> {
    loop {
        let (msg, raw) = client.recv_timeout(Duration::from_secs(5)).await?;
        match msg {
            ServerMsg::State { view } => {
                {
                    let mut c = checks.lock().await;
                    check_view(&view, *last_seq, &raw, &mut c);
                }
                *last_seq = Some(view.seq);
                return Ok(view);
            }
            ServerMsg::Err { msg } => anyhow::bail!(msg),
            _ => continue,
        }
    }
}

async fn run_mem(url: &str, http: &str, codec: Codec, args: &RunArgs) -> anyhow::Result<MemReport> {
    let rss_idle = fetch_rss(http).await?;
    let rooms = args.rooms;
    let players = args.players;
    let mut held = Vec::new();
    for r in 0..rooms {
        if args.ramp > 0 && r > 0 && r % args.ramp == 0 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let room = format!("m{r:04}");
        let mut clients = Vec::new();
        for _ in 0..players {
            clients.push(Client::connect(url, codec).await?);
        }
        clients[0]
            .send(&ClientMsg::Create {
                name: "p0".into(),
                room: room.clone(),
                seats: players,
                seed: r as u64 + 1,
            })
            .await?;
        wait_hello(&mut clients[0]).await?;
        for i in 1..players as usize {
            clients[i]
                .send(&ClientMsg::Join {
                    name: format!("p{i}"),
                    room: room.clone(),
                })
                .await?;
            wait_hello(&mut clients[i]).await?;
        }
        wait_full_lobby(&mut clients[0], players).await?;
        clients[0].send(&ClientMsg::Start).await?;
        let dummy_checks = Arc::new(Mutex::new(CheckCounts::default()));
        for c in clients.iter_mut() {
            let mut seq = None;
            let _ = wait_state(c, &mut seq, &dummy_checks).await?;
        }
        held.push(clients);
    }
    tokio::time::sleep(Duration::from_millis(200)).await;
    let rss_loaded = fetch_rss(http).await?;
    let delta = rss_loaded.saturating_sub(rss_idle);
    let clients_n = rooms * players as usize;
    drop(held);
    Ok(MemReport {
        rooms,
        clients: clients_n,
        rss_idle_kb: rss_idle,
        rss_loaded_kb: rss_loaded,
        rss_delta_kb: delta,
        bytes_per_room: if rooms == 0 {
            0
        } else {
            delta * 1024 / rooms as u64
        },
        bytes_per_client: if clients_n == 0 {
            0
        } else {
            delta * 1024 / clients_n as u64
        },
    })
}

async fn fetch_rss(http: &str) -> anyhow::Result<u64> {
    let url = format!("{http}/metrics");
    let body = http_get(&url).await?;
    let v: serde_json::Value = serde_json::from_str(&body)?;
    Ok(v.get("rss_kb").and_then(|x| x.as_u64()).unwrap_or(0))
}

async fn http_get(url: &str) -> anyhow::Result<String> {
    let url = url.to_string();
    tokio::task::spawn_blocking(move || {
        let rest = url.strip_prefix("http://").unwrap_or(&url);
        let (hostport, path) = rest.split_once('/').unwrap_or((rest, ""));
        let path = format!("/{path}");
        let mut stream = std::net::TcpStream::connect(hostport)?;
        use std::io::{Read, Write};
        write!(
            stream,
            "GET {path} HTTP/1.1\r\nHost: {hostport}\r\nConnection: close\r\n\r\n"
        )?;
        let mut buf = String::new();
        stream.read_to_string(&mut buf)?;
        let body = buf.split("\r\n\r\n").nth(1).unwrap_or("").to_string();
        Ok::<_, anyhow::Error>(body)
    })
    .await?
}

#[derive(Serialize)]
struct CodecBench {
    iters: u32,
    json_encode_ns: u64,
    json_decode_ns: u64,
    json_bytes: usize,
    bin_encode_ns: u64,
    bin_decode_ns: u64,
    bin_bytes: usize,
}

fn run_codec_bench(iters: u32) -> anyhow::Result<CodecBench> {
    let game = coup_core::new_game(4, 1);
    let msg = ServerMsg::State {
        view: coup_core::project(&game, 0),
    };
    let json = coup_core::encode_server(Codec::Json, &msg).map_err(|e| anyhow!(e))?;
    let bin = coup_core::encode_server(Codec::Bin, &msg).map_err(|e| anyhow!(e))?;
    let json_encode_ns = time_ns(iters, || {
        let _ = coup_core::encode_server(Codec::Json, &msg).unwrap();
    });
    let json_decode_ns = time_ns(iters, || {
        let _ = coup_core::decode_server(Codec::Json, &json).unwrap();
    });
    let bin_encode_ns = time_ns(iters, || {
        let _ = coup_core::encode_server(Codec::Bin, &msg).unwrap();
    });
    let bin_decode_ns = time_ns(iters, || {
        let _ = coup_core::decode_server(Codec::Bin, &bin).unwrap();
    });
    Ok(CodecBench {
        iters,
        json_encode_ns,
        json_decode_ns,
        json_bytes: json.len(),
        bin_encode_ns,
        bin_decode_ns,
        bin_bytes: bin.len(),
    })
}

fn time_ns(iters: u32, mut f: impl FnMut()) -> u64 {
    for _ in 0..1000 {
        f();
    }
    let t0 = Instant::now();
    for _ in 0..iters {
        f();
    }
    (t0.elapsed().as_nanos() as u64) / iters as u64
}

fn rustc_version() -> String {
    std::process::Command::new("rustc")
        .arg("--version")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .unwrap_or_default()
        .trim()
        .to_string()
}

fn print_json<T: Serialize>(v: &T) -> anyhow::Result<()> {
    println!("{}", serde_json::to_string_pretty(v)?);
    Ok(())
}

fn fail_if_broken(report: &LoadReport) -> anyhow::Result<()> {
    if report.errors > 0 || report.checks.failed() > 0 {
        anyhow::bail!(
            "load failed: errors={} checks={:?}",
            report.errors,
            report.checks
        );
    }
    if report.actions == 0 {
        anyhow::bail!("load produced zero actions");
    }
    Ok(())
}
