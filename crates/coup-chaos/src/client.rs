use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use tokio::sync::mpsc;
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::protocol::Message;

use crate::engine::{Command, PlayerView};
use crate::invariants::check_view;
use crate::protocol::{decode_server, encode_client, ClientMsg, ServerMsg};
use crate::rng::Rng;

#[derive(Clone, Debug)]
pub struct BotConfig {
    pub url: String,
    pub name: String,
    pub room: String,
    pub players: u8,
    pub seed: u64,
    pub command_timeout: Duration,
    pub game_timeout: Duration,
}

#[derive(Clone, Debug, Default)]
pub struct BotReport {
    pub player_id: Option<u8>,
    pub winner: Option<u8>,
    pub last_seq: u64,
    pub reconnects: u64,
    pub commands_sent: u64,
    pub corruption: Vec<String>,
    pub error: Option<String>,
}

pub async fn run_bot(cfg: BotConfig) -> BotReport {
    let mut report = BotReport::default();
    let started = Instant::now();
    let mut session: Option<String> = None;
    let mut rng = Rng::new(cfg.seed);
    let mut command_seq = 0u64;
    let mut last_progress = Instant::now();

    while started.elapsed() < cfg.game_timeout {
        if report.winner.is_some() {
            return report;
        }
        match connect_async(&cfg.url).await {
            Ok((ws, _)) => {
                if session.is_some() {
                    report.reconnects += 1;
                }
                let (mut sink, mut stream) = ws.split();
                let hello = if let Some(session) = &session {
                    ClientMsg::Reconnect {
                        session: session.clone(),
                    }
                } else {
                    ClientMsg::Hello {
                        name: cfg.name.clone(),
                        room: cfg.room.clone(),
                        players: Some(cfg.players),
                        session: None,
                    }
                };
                if sink
                    .send(Message::Text(encode_client(&hello)))
                    .await
                    .is_err()
                {
                    tokio::time::sleep(Duration::from_millis(40)).await;
                    continue;
                }

                let mut view: Option<PlayerView> = None;
                let mut pending: Option<(String, Command)> = None;
                let mut last_send = Instant::now();
                let (tick_tx, mut tick_rx) = mpsc::unbounded_channel();
                let ticker = tokio::spawn(async move {
                    let mut interval = tokio::time::interval(Duration::from_millis(120));
                    loop {
                        interval.tick().await;
                        if tick_tx.send(()).is_err() {
                            break;
                        }
                    }
                });

                loop {
                    if started.elapsed() >= cfg.game_timeout {
                        report.error = Some("game timeout".into());
                        ticker.abort();
                        return report;
                    }
                    if last_progress.elapsed() > Duration::from_secs(55) {
                        report.error = Some("deadlock: no progress for 55s".into());
                        ticker.abort();
                        return report;
                    }

                    tokio::select! {
                        _ = tick_rx.recv() => {
                            if pending.is_some() && last_send.elapsed() >= cfg.command_timeout {
                                if let Some((id, cmd)) = &pending {
                                    let msg = ClientMsg::Cmd { command_id: id.clone(), cmd: cmd.clone() };
                                    let _ = sink.send(Message::Text(encode_client(&msg))).await;
                                    last_send = Instant::now();
                                    report.commands_sent += 1;
                                }
                            } else if pending.is_none() {
                                if let Some(current) = &view {
                                    if let Some(cmd) = choose_move(current, &mut rng) {
                                        command_seq += 1;
                                        let id = format!("{}-{}-{}", cfg.name, command_seq, current.you);
                                        let msg = ClientMsg::Cmd { command_id: id.clone(), cmd: cmd.clone() };
                                        if sink.send(Message::Text(encode_client(&msg))).await.is_err() {
                                            break;
                                        }
                                        pending = Some((id, cmd));
                                        last_send = Instant::now();
                                        report.commands_sent += 1;
                                    } else if last_send.elapsed() >= Duration::from_millis(400) {
                                        let _ = sink.send(Message::Text(encode_client(&ClientMsg::Sync))).await;
                                        last_send = Instant::now();
                                    }
                                } else if last_send.elapsed() >= Duration::from_millis(400) {
                                    let retry = if let Some(session) = &session {
                                        ClientMsg::Reconnect { session: session.clone() }
                                    } else {
                                        ClientMsg::Hello {
                                            name: cfg.name.clone(),
                                            room: cfg.room.clone(),
                                            players: Some(cfg.players),
                                            session: None,
                                        }
                                    };
                                    let _ = sink.send(Message::Text(encode_client(&retry))).await;
                                    last_send = Instant::now();
                                }
                            }
                        }
                        incoming = stream.next() => {
                            let Some(incoming) = incoming else { break };
                            let Ok(incoming) = incoming else { break };
                            let text = match incoming {
                                Message::Text(t) => t,
                                Message::Close(_) => break,
                                _ => continue,
                            };
                            let parsed = match decode_server(&text) {
                                Ok(m) => m,
                                Err(e) => {
                                    report.corruption.push(format!("undecodable server frame: {e}"));
                                    continue;
                                }
                            };
                            match parsed {
                                ServerMsg::Welcome { session: new_session, player_id, .. } => {
                                    session = Some(new_session);
                                    report.player_id = Some(player_id);
                                    last_progress = Instant::now();
                                }
                                ServerMsg::Snapshot { seq, view: next } => {
                                    if seq < report.last_seq {
                                        continue;
                                    }
                                    if let Some(player_id) = report.player_id {
                                        let corruption = check_view(&next, player_id);
                                        if !corruption.ok() {
                                            report.corruption.extend(corruption.reasons);
                                        }
                                    }
                                    if seq > report.last_seq {
                                        last_progress = Instant::now();
                                    }
                                    report.last_seq = seq;
                                    if next.winner.is_some() {
                                        report.winner = next.winner;
                                        ticker.abort();
                                        return report;
                                    }
                                    if pending.is_some() {
                                        // Snapshot progress means the command landed or the window moved.
                                        if view.as_ref().map(|v| format!("{:?}", v.phase)) != Some(format!("{:?}", next.phase))
                                            || view.as_ref().map(|v| v.legal_moves.len()) != Some(next.legal_moves.len())
                                        {
                                            pending = None;
                                        }
                                    }
                                    view = Some(next);
                                }
                                ServerMsg::Ack { command_id, ok, error } => {
                                    if pending.as_ref().map(|(id, _)| id == &command_id).unwrap_or(false) {
                                        if ok {
                                            pending = None;
                                            last_progress = Instant::now();
                                        } else if error.as_deref() == Some("duplicate") {
                                            pending = None;
                                        } else {
                                            // Illegal or stale: drop and wait for a fresh snapshot.
                                            pending = None;
                                        }
                                    }
                                }
                                ServerMsg::Error { message } => {
                                    if message.contains("session replaced") {
                                        break;
                                    }
                                    if message.contains("already started") && session.is_none() {
                                        // Keep retrying hello; the server rebinds by name.
                                    }
                                }
                                ServerMsg::Pong => {}
                            }
                        }
                    }
                }
                ticker.abort();
            }
            Err(_) => {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        }
        tokio::time::sleep(Duration::from_millis(30 + (rng.next_u32() as u64 % 40))).await;
    }

    if report.winner.is_none() && report.error.is_none() {
        report.error = Some("game timeout".into());
    }
    report
}

fn choose_move(view: &PlayerView, rng: &mut Rng) -> Option<Command> {
    if view.legal_moves.is_empty() {
        return None;
    }
    // Finish games quickly under injected latency: coup when legal, otherwise
    // prefer truthful claims and rare challenges.
    if let Some(cmd) = view
        .legal_moves
        .iter()
        .find(|cmd| matches!(cmd, Command::Coup { .. }))
    {
        return Some(cmd.clone());
    }
    if view
        .legal_moves
        .iter()
        .any(|c| matches!(c, Command::Prove { .. }))
    {
        return view
            .legal_moves
            .iter()
            .find(|c| matches!(c, Command::Prove { .. }))
            .cloned();
    }
    if view.legal_moves.iter().any(|c| {
        matches!(
            c,
            Command::Reveal { .. } | Command::ReturnCards { .. } | Command::Concede
        )
    }) && !view
        .legal_moves
        .iter()
        .any(|c| matches!(c, Command::Income))
    {
        return rng.choose(&view.legal_moves).cloned();
    }
    if view
        .legal_moves
        .iter()
        .any(|c| matches!(c, Command::Challenge | Command::Pass))
    {
        if rng.gen_bool(0.12) {
            return Some(Command::Challenge);
        }
        return Some(Command::Pass);
    }
    if view
        .legal_moves
        .iter()
        .any(|c| matches!(c, Command::Block { .. } | Command::Pass))
    {
        let blocks: Vec<Command> = view
            .legal_moves
            .iter()
            .filter(|c| matches!(c, Command::Block { .. }))
            .cloned()
            .collect();
        if !blocks.is_empty() && rng.gen_bool(0.35) {
            return rng.choose(&blocks).cloned();
        }
        return Some(Command::Pass);
    }

    let preferred = [
        Command::Tax,
        Command::Steal { target: 0 },
        Command::Assassinate { target: 0 },
        Command::Income,
        Command::ForeignAid,
        Command::Exchange,
    ];
    for pref in preferred {
        let matches: Vec<Command> = view
            .legal_moves
            .iter()
            .filter(|cmd| same_kind(cmd, &pref))
            .cloned()
            .collect();
        if !matches.is_empty() && rng.gen_bool(0.55) {
            return rng.choose(&matches).cloned();
        }
    }
    rng.choose(&view.legal_moves).cloned()
}

fn same_kind(a: &Command, b: &Command) -> bool {
    std::mem::discriminant(a) == std::mem::discriminant(b)
}
