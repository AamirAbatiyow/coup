use crate::metrics::Metrics;
use crate::narrate::narrate_command;
use crate::protocol::{parse_difficulty, ClientMessage};
use crate::snapshot::{
    build_snapshot, find_leaked_card_ids, hidden_ids_for_viewer, RoomView, SeatView, TableEvent,
};
use coup_bot::{act, timeout_command, Difficulty};
use coup_engine::{
    apply, create_game, create_rng, legal_moves, ApplyResult, Command, CreateGameInput, GameState,
    Mulberry32, Phase,
};
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};
use tokio::time::{sleep_until, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Player,
    Spectator,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Role::Player => "player",
            Role::Spectator => "spectator",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Seat {
    pub id: String,
    pub name: String,
    #[allow(dead_code)]
    pub token: String,
    pub connected: bool,
    pub bot: bool,
    pub difficulty: Option<Difficulty>,
}

#[derive(Clone, Debug)]
pub struct Spectator {
    pub id: String,
    pub name: String,
    #[allow(dead_code)]
    pub token: String,
    pub connected: bool,
}

#[derive(Clone, Debug)]
pub struct Processed {
    pub ok: bool,
    pub code: Option<String>,
    pub message: Option<String>,
}

pub struct Room {
    pub code: String,
    pub host_id: String,
    pub seats: Vec<Seat>,
    pub spectators: Vec<Spectator>,
    pub game: Option<GameState>,
    pub rng: Option<Mulberry32>,
    pub seed: u32,
    pub started: bool,
    pub log: Vec<String>,
    pub processed: HashMap<String, Processed>,
    pub window_id: u64,
    pub table_seq: u64,
    pub table_events: Vec<TableEvent>,
    pub sockets: HashMap<String, (u64, mpsc::UnboundedSender<String>)>,
}

pub enum RoomMsg {
    Attach {
        occupant_id: String,
        role: Role,
        conn_id: u64,
        tx: mpsc::UnboundedSender<String>,
        reply: oneshot::Sender<()>,
    },
    Detach {
        occupant_id: String,
        conn_id: u64,
    },
    Client {
        occupant_id: String,
        role: Role,
        message: ClientMessage,
        tx: mpsc::UnboundedSender<String>,
    },
    JoinPlayer {
        seat: Seat,
        reply: oneshot::Sender<Result<(), (u16, String)>>,
    },
    JoinSpectator {
        spectator: Spectator,
        reply: oneshot::Sender<()>,
    },
    QuickStart {
        occupant_id: String,
        reply: oneshot::Sender<Result<(), String>>,
    },
}

#[derive(Clone)]
pub struct RoomConfig {
    pub seed: Option<u32>,
    pub response_timeout_ms: u64,
    pub bot_delay_ms: u64,
}

impl Room {
    pub fn new(code: String, host: Seat) -> Self {
        let host_id = host.id.clone();
        Self {
            code,
            host_id,
            seats: vec![host],
            spectators: Vec::new(),
            game: None,
            rng: None,
            seed: 0,
            started: false,
            log: Vec::new(),
            processed: HashMap::new(),
            window_id: 0,
            table_seq: 0,
            table_events: Vec::new(),
            sockets: HashMap::new(),
        }
    }

    fn names(&self) -> HashMap<String, String> {
        self.seats
            .iter()
            .map(|seat| (seat.id.clone(), seat.name.clone()))
            .collect()
    }

    fn view(&self) -> RoomView {
        RoomView {
            code: self.code.clone(),
            host_id: self.host_id.clone(),
            started: self.started,
            seats: self
                .seats
                .iter()
                .map(|seat| SeatView {
                    id: seat.id.clone(),
                    name: seat.name.clone(),
                    connected: seat.connected,
                    bot: seat.bot,
                    difficulty: seat.difficulty.map(|d| d.as_str().to_string()),
                })
                .collect(),
            game: self.game.clone(),
            log: self.log.clone(),
            window_id: self.window_id,
            table_events: self.table_events.clone(),
        }
    }

    fn occupant(&self, id: &str) -> Option<(Role, bool, String)> {
        if let Some(seat) = self.seats.iter().find(|seat| seat.id == id) {
            return Some((Role::Player, seat.connected, seat.name.clone()));
        }
        self.spectators.iter().find(|spec| spec.id == id).map(|spec| {
            (Role::Spectator, spec.connected, spec.name.clone())
        })
    }

    fn set_connected(&mut self, id: &str, connected: bool) {
        if let Some(seat) = self.seats.iter_mut().find(|seat| seat.id == id) {
            seat.connected = connected;
            return;
        }
        if let Some(spec) = self.spectators.iter_mut().find(|spec| spec.id == id) {
            spec.connected = connected;
        }
    }

    fn transfer_host(&mut self) {
        let host_ok = self
            .seats
            .iter()
            .any(|seat| seat.id == self.host_id && seat.connected && !seat.bot);
        if host_ok {
            return;
        }
        if let Some(next) = self
            .seats
            .iter()
            .find(|seat| seat.connected && !seat.bot)
            .map(|seat| (seat.id.clone(), seat.name.clone()))
        {
            if next.0 != self.host_id {
                self.host_id = next.0;
                self.log.push(format!("{} is now host.", next.1));
            }
        }
    }

    fn send_json(tx: &mpsc::UnboundedSender<String>, value: serde_json::Value) {
        let _ = tx.send(value.to_string());
    }

    fn error(tx: &mpsc::UnboundedSender<String>, code: &str, message: &str) {
        Self::send_json(
            tx,
            json!({"type":"error","code":code,"message":message}),
        );
    }

    fn start_match(&mut self, seed: u32) {
        self.seed = seed;
        let mut rng = create_rng(seed);
        let ids: Vec<String> = self.seats.iter().map(|seat| seat.id.clone()).collect();
        let game = create_game(
            CreateGameInput {
                player_ids: &ids,
                starting_player_id: ids.first().map(String::as_str),
                bank: None,
            },
            &mut rng,
        )
        .expect("valid table");
        let first = self
            .seats
            .iter()
            .find(|seat| seat.id == game.actor)
            .map(|seat| seat.name.clone())
            .unwrap_or_else(|| "A player".into());
        self.rng = Some(rng);
        self.game = Some(game);
        self.started = true;
        self.processed.clear();
        self.window_id = self.window_id.saturating_add(1);
        self.table_seq = 0;
        self.table_events.clear();
        self.log = vec![format!("Game started. {first} acts first.")];
    }

    fn record_table_events(
        &mut self,
        player_id: &str,
        command: &Command,
        prev: &GameState,
        next: &GameState,
    ) {
        let mut events = Vec::new();
        if let Command::Prove { influence_index } = command {
            if let Some(card) = prev
                .players
                .iter()
                .find(|player| player.id == player_id)
                .and_then(|player| player.influences.get(*influence_index))
            {
                self.table_seq = self.table_seq.saturating_add(1);
                events.push(TableEvent {
                    seq: self.table_seq,
                    kind: "proveShuffle".into(),
                    player_id: player_id.to_string(),
                    role: Some(card.role),
                });
            }
        }
        let opened_exchange = !matches!(prev.phase, Phase::AwaitExchange { .. })
            && matches!(next.phase, Phase::AwaitExchange { .. });
        if opened_exchange {
            if let Phase::AwaitExchange { actor, .. } = &next.phase {
                self.table_seq = self.table_seq.saturating_add(1);
                events.push(TableEvent {
                    seq: self.table_seq,
                    kind: "exchangeDraw".into(),
                    player_id: actor.clone(),
                    role: None,
                });
            }
        }
        if matches!(command, Command::ReturnCards { .. }) {
            self.table_seq = self.table_seq.saturating_add(1);
            events.push(TableEvent {
                seq: self.table_seq,
                kind: "exchangeReturn".into(),
                player_id: player_id.to_string(),
                role: None,
            });
        }
        self.table_events = events;
    }

    fn apply_seat_command(&mut self, player_id: &str, command: &Command) -> Processed {
        let Some(game) = self.game.as_ref() else {
            return Processed {
                ok: false,
                code: Some("wrong_phase".into()),
                message: Some("Game has not started".into()),
            };
        };
        let Some(rng) = self.rng.as_mut() else {
            return Processed {
                ok: false,
                code: Some("wrong_phase".into()),
                message: Some("Game has not started".into()),
            };
        };
        let prev = game.clone();
        match apply(game, player_id, command, rng) {
            ApplyResult::Ok(next) => {
                self.log
                    .extend(narrate_command(&self.names(), player_id, command, &prev, &next));
                self.record_table_events(player_id, command, &prev, &next);
                self.game = Some(next);
                self.window_id = self.window_id.saturating_add(1);
                Processed {
                    ok: true,
                    code: None,
                    message: None,
                }
            }
            ApplyResult::Err(err) => Processed {
                ok: false,
                code: Some(err.code.as_str().into()),
                message: Some(err.message),
            },
        }
    }

    fn broadcast(&mut self, metrics: &Metrics) {
        let view = self.view();
        let sockets: Vec<(String, mpsc::UnboundedSender<String>, Role)> = self
            .seats
            .iter()
            .filter(|seat| !seat.bot)
            .filter_map(|seat| {
                self.sockets
                    .get(&seat.id)
                    .map(|(_, tx)| (seat.id.clone(), tx.clone(), Role::Player))
            })
            .chain(self.spectators.iter().filter_map(|spec| {
                self.sockets
                    .get(&spec.id)
                    .map(|(_, tx)| (spec.id.clone(), tx.clone(), Role::Spectator))
            }))
            .collect();
        for (id, tx, role) in sockets {
            let snapshot = build_snapshot(&view, Some(&id), role.as_str());
            let frame = json!({"type":"snapshot","snapshot": snapshot});
            let raw = frame.to_string();
            if let Some(game) = &self.game {
                let hidden = hidden_ids_for_viewer(
                    game,
                    if role == Role::Player {
                        Some(id.as_str())
                    } else {
                        None
                    },
                );
                let leaked = find_leaked_card_ids(&raw, &hidden);
                if !leaked.is_empty() {
                    tracing::error!("hidden card leak for {id}: {leaked:?}");
                    continue;
                }
            }
            let _ = tx.send(raw);
            metrics.snapshots.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn next_bot(&self) -> Option<(String, Difficulty)> {
        let game = self.game.as_ref()?;
        if matches!(game.phase, Phase::GameOver { .. }) {
            return None;
        }
        let bot_ids: HashSet<&str> = self
            .seats
            .iter()
            .filter(|seat| seat.bot)
            .map(|seat| seat.id.as_str())
            .collect();
        legal_moves(game).into_iter().find_map(|mv| {
            if bot_ids.contains(mv.player_id.as_str()) {
                let difficulty = self
                    .seats
                    .iter()
                    .find(|seat| seat.id == mv.player_id)
                    .and_then(|seat| seat.difficulty)
                    .unwrap_or(Difficulty::Tactical);
                Some((mv.player_id, difficulty))
            } else {
                None
            }
        })
    }

    fn human_waiting(&self) -> Vec<String> {
        let Some(game) = &self.game else {
            return Vec::new();
        };
        let mut ids = Vec::new();
        for mv in legal_moves(game) {
            if self
                .seats
                .iter()
                .any(|seat| seat.id == mv.player_id && !seat.bot)
                && !ids.contains(&mv.player_id)
            {
                ids.push(mv.player_id);
            }
        }
        ids
    }

    fn bot_delay(&self, difficulty: Difficulty, base: u64) -> Duration {
        if base == 0 {
            return Duration::from_millis(0);
        }
        let extra = match difficulty {
            Difficulty::Casual => 180,
            Difficulty::Tactical => 80,
            Difficulty::Shark => 140,
        };
        let jitter = (self.window_id % 7) * 35;
        Duration::from_millis(base + extra + jitter)
    }
}

pub async fn run_room(
    mut room: Room,
    mut rx: mpsc::Receiver<RoomMsg>,
    config: RoomConfig,
    metrics: Arc<Metrics>,
) {
    let mut bot_deadline: Option<Instant> = None;
    let mut timeout_deadline: Option<Instant> = None;

    loop {
        let sleep = match (bot_deadline, timeout_deadline) {
            (Some(bot), Some(timeout)) => Some(bot.min(timeout)),
            (Some(bot), None) => Some(bot),
            (None, Some(timeout)) => Some(timeout),
            (None, None) => None,
        };

        tokio::select! {
            msg = rx.recv() => {
                let Some(msg) = msg else { break; };
                match msg {
                    RoomMsg::Attach { occupant_id, role, conn_id, tx, reply } => {
                        if let Some((_, old)) = room.sockets.get(&occupant_id) {
                            let _ = old.send(json!({"type":"error","code":"replaced","message":"Reconnected elsewhere"}).to_string());
                        }
                        room.sockets.insert(occupant_id.clone(), (conn_id, tx.clone()));
                        let who = room.occupant(&occupant_id);
                        let was_connected = who.as_ref().map(|entry| entry.1).unwrap_or(false);
                        room.set_connected(&occupant_id, true);
                        if room.game.is_some() && who.is_some() && !was_connected {
                            if let Some((_, _, name)) = who {
                                room.log.push(format!("{name} reconnected."));
                            }
                        }
                        room.transfer_host();
                        Room::send_json(&tx, json!({
                            "type":"welcome",
                            "playerId": occupant_id,
                            "roomCode": room.code,
                            "role": role.as_str(),
                            "joinPath": format!("/?room={}", room.code),
                        }));
                        room.broadcast(&metrics);
                        let _ = reply.send(());
                    }
                    RoomMsg::Detach { occupant_id, conn_id } => {
                        if room.sockets.get(&occupant_id).map(|entry| entry.0) == Some(conn_id) {
                            room.sockets.remove(&occupant_id);
                            room.set_connected(&occupant_id, false);
                            if let Some((_, _, name)) = room.occupant(&occupant_id) {
                                room.log.push(format!("{name} disconnected."));
                            }
                            room.transfer_host();
                            room.broadcast(&metrics);
                        }
                    }
                    RoomMsg::JoinPlayer { seat, reply } => {
                        if room.started {
                            let _ = reply.send(Err((409, "game already started; join as spectator".into())));
                        } else if room.seats.len() >= 6 {
                            let _ = reply.send(Err((409, "room is full".into())));
                        } else {
                            room.seats.push(seat);
                            room.broadcast(&metrics);
                            let _ = reply.send(Ok(()));
                        }
                    }
                    RoomMsg::JoinSpectator { spectator, reply } => {
                        room.spectators.push(spectator);
                        room.broadcast(&metrics);
                        let _ = reply.send(());
                    }
                    RoomMsg::QuickStart { occupant_id, reply } => {
                        if occupant_id != room.host_id {
                            let _ = reply.send(Err("only the host can start".into()));
                        } else if room.started {
                            let _ = reply.send(Err("already started".into()));
                        } else {
                            let (sink, _) = mpsc::unbounded_channel();
                            while room.seats.len() < 4 {
                                handle_client(
                                    &mut room,
                                    &occupant_id,
                                    Role::Player,
                                    ClientMessage::AddBot { difficulty: None },
                                    &sink,
                                    &metrics,
                                    &config,
                                );
                            }
                            handle_client(
                                &mut room,
                                &occupant_id,
                                Role::Player,
                                ClientMessage::Start,
                                &sink,
                                &metrics,
                                &config,
                            );
                            room.broadcast(&metrics);
                            if room.started {
                                let _ = reply.send(Ok(()));
                            } else {
                                let _ = reply.send(Err("quick start failed".into()));
                            }
                        }
                    }
                    RoomMsg::Client { occupant_id, role, message, tx } => {
                        handle_client(&mut room, &occupant_id, role, message, &tx, &metrics, &config);
                        room.broadcast(&metrics);
                    }
                }
            }
            _ = async {
                if let Some(deadline) = sleep {
                    sleep_until(deadline).await;
                } else {
                    std::future::pending::<()>().await;
                }
            } => {
                let now = Instant::now();
                if bot_deadline.is_some_and(|deadline| deadline <= now) {
                    if let Some((bot_id, difficulty)) = room.next_bot() {
                        if let Some(game) = room.game.clone() {
                            let seed = (room.seed as u64).wrapping_add(room.log.len() as u64 * 997);
                            if let Some(command) = act(difficulty, &game, &bot_id, seed) {
                                room.apply_seat_command(&bot_id, &command);
                                room.broadcast(&metrics);
                            }
                        }
                    }
                }
                if timeout_deadline.is_some_and(|deadline| deadline <= now) {
                    let waiting = room.human_waiting();
                    for player_id in waiting {
                        let Some(game) = room.game.clone() else { break; };
                        let legal = coup_engine::legal_moves_for_player(&game, &player_id);
                        if let Some(command) = timeout_command(&legal) {
                            let name = room.seats.iter().find(|seat| seat.id == player_id).map(|seat| seat.name.clone());
                            let result = room.apply_seat_command(&player_id, &command);
                            if result.ok {
                                if let Some(name) = name {
                                    room.log.push(format!("{name} stalled and was auto-played."));
                                }
                            }
                        }
                    }
                    room.broadcast(&metrics);
                }
            }
        }

        bot_deadline = room.next_bot().map(|(_, difficulty)| {
            Instant::now() + room.bot_delay(difficulty, config.bot_delay_ms)
        });
        timeout_deadline = if config.response_timeout_ms > 0 && !room.human_waiting().is_empty() {
            Some(Instant::now() + Duration::from_millis(config.response_timeout_ms))
        } else {
            None
        };
    }
}

fn handle_client(
    room: &mut Room,
    occupant_id: &str,
    role: Role,
    message: ClientMessage,
    tx: &mpsc::UnboundedSender<String>,
    metrics: &Metrics,
    config: &RoomConfig,
) {
    if role != Role::Player {
        Room::error(tx, "forbidden", "Spectators cannot act");
        return;
    }
    match message {
        ClientMessage::Hello { .. } => {}
        ClientMessage::AddBot { difficulty } => {
            if occupant_id != room.host_id {
                Room::error(tx, "forbidden", "Only the host can add a bot");
                return;
            }
            if room.started {
                Room::error(tx, "wrong_phase", "Cannot add a bot after start");
                return;
            }
            if room.seats.len() >= 6 {
                Room::error(tx, "illegal_action", "Room is full");
                return;
            }
            let bot_count = room.seats.iter().filter(|seat| seat.bot).count();
            let difficulty = parse_difficulty(difficulty.as_deref(), bot_count);
            let mut n = bot_count + 1;
            let mut name = format!("Bot {n} ({})", difficulty.as_str());
            while room
                .seats
                .iter()
                .any(|seat| seat.name.eq_ignore_ascii_case(&name))
            {
                n += 1;
                name = format!("Bot {n} ({})", difficulty.as_str());
            }
            room.seats.push(Seat {
                id: format!("bot_{}", uuid::Uuid::new_v4().simple()),
                name: name.clone(),
                token: uuid::Uuid::new_v4().simple().to_string(),
                connected: true,
                bot: true,
                difficulty: Some(difficulty),
            });
            room.log.push(format!("{name} joined."));
        }
        ClientMessage::RemoveBot { bot_id } => {
            if occupant_id != room.host_id {
                Room::error(tx, "forbidden", "Only the host can remove a bot");
                return;
            }
            if room.started {
                Room::error(tx, "wrong_phase", "Cannot remove a bot after start");
                return;
            }
            if let Some(index) = room
                .seats
                .iter()
                .position(|seat| seat.id == bot_id && seat.bot)
            {
                let removed = room.seats.remove(index);
                room.log.push(format!("{} left.", removed.name));
            } else {
                Room::error(tx, "not_found", "Bot not found");
            }
        }
        ClientMessage::Start => {
            if occupant_id != room.host_id {
                Room::error(tx, "forbidden", "Only the host can start");
                return;
            }
            if room.started {
                Room::error(tx, "wrong_phase", "Already started");
                return;
            }
            if room.seats.len() < 2 {
                Room::error(tx, "illegal_action", "Need at least 2 players");
                return;
            }
            let seed = config.seed.unwrap_or_else(rand_seed);
            room.start_match(seed);
        }
        ClientMessage::Rematch => {
            if occupant_id != room.host_id {
                Room::error(tx, "forbidden", "Only the host can rematch");
                return;
            }
            if !matches!(room.game.as_ref().map(|game| &game.phase), Some(Phase::GameOver { .. })) {
                Room::error(tx, "wrong_phase", "Rematch only after a finished game");
                return;
            }
            room.start_match(config.seed.unwrap_or_else(rand_seed).wrapping_add(1));
        }
        ClientMessage::Command {
            command_id,
            command,
            player_id,
            turn_id,
            window_id,
        } => {
            metrics.commands.fetch_add(1, Ordering::Relaxed);
            if room.game.is_none() {
                Room::error(tx, "wrong_phase", "Game has not started");
                metrics.rejected.fetch_add(1, Ordering::Relaxed);
                return;
            }
            if let Some(claimed) = player_id {
                if claimed != occupant_id {
                    Room::error(tx, "spoofed_player", "playerId does not match session");
                    metrics.rejected.fetch_add(1, Ordering::Relaxed);
                    return;
                }
            }
            if let (Some(turn_id), Some(game)) = (turn_id, room.game.as_ref()) {
                if turn_id != game.turn {
                    Room::error(tx, "stale_window", "Command turnId does not match the current turn");
                    metrics.rejected.fetch_add(1, Ordering::Relaxed);
                    return;
                }
            }
            if let Some(window_id) = window_id {
                if window_id != room.window_id {
                    Room::error(
                        tx,
                        "stale_window",
                        "Command windowId does not match the current window",
                    );
                    metrics.rejected.fetch_add(1, Ordering::Relaxed);
                    return;
                }
            }
            if !(8..=80).contains(&command_id.len()) {
                Room::error(tx, "malformed", "Malformed payload");
                return;
            }
            let key = format!("{occupant_id}:{command_id}");
            if let Some(prior) = room.processed.get(&key).cloned() {
                if !prior.ok {
                    Room::error(
                        tx,
                        prior.code.as_deref().unwrap_or("illegal_action"),
                        prior.message.as_deref().unwrap_or("Command rejected"),
                    );
                }
                let snapshot = build_snapshot(&room.view(), Some(occupant_id), "player");
                Room::send_json(tx, json!({"type":"snapshot","snapshot": snapshot}));
                return;
            }
            let result = room.apply_seat_command(occupant_id, &command);
            room.processed.insert(key, result.clone());
            if !result.ok {
                metrics.rejected.fetch_add(1, Ordering::Relaxed);
                Room::error(
                    tx,
                    result.code.as_deref().unwrap_or("illegal_action"),
                    result.message.as_deref().unwrap_or("Command rejected"),
                );
            }
        }
    }
}

fn rand_seed() -> u32 {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(1);
    (nanos as u32) ^ ((nanos >> 32) as u32)
}
