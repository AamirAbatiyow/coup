use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant};

use coup_engine::{project, Command, Event, Game, Phase, PlayerId};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use tokio::sync::{mpsc, oneshot};

use crate::bot;
use crate::hub::Hub;
use crate::protocol::{parse_player, to_command, ClientMsg, ServerMsg};
use crate::snapshot::{RoomSnapshot, SeatView};

const MAILBOX: usize = 128;
const SEEN_CAP: usize = 64;

#[derive(Clone)]
pub struct Config {
    pub stall: Duration,
    pub bot_delay: Duration,
}

impl Default for Config {
    fn default() -> Self {
        Self::from_env()
    }
}

impl Config {
    pub fn from_env() -> Self {
        Self {
            stall: Duration::from_millis(env_u64("COUP_STALL_MS", 90_000)),
            bot_delay: Duration::from_millis(env_u64("COUP_BOT_DELAY_MS", 250)),
        }
    }

    pub fn testing() -> Self {
        Self {
            stall: Duration::from_millis(env_u64("COUP_STALL_MS", 90_000)),
            bot_delay: Duration::from_millis(0),
        }
    }
}

fn env_u64(key: &str, default: u64) -> u64 {
    std::env::var(key)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

#[derive(Clone, Debug)]
pub struct Seated {
    pub player: PlayerId,
    pub token: String,
    pub code: String,
}

pub enum RoomMsg {
    Handshake {
        msg: ClientMsg,
        outbound: mpsc::Sender<ServerMsg>,
        conn: u64,
        reply: oneshot::Sender<Result<Seated, ServerMsg>>,
    },
    Command {
        player: PlayerId,
        msg: ClientMsg,
        reply: oneshot::Sender<ServerMsg>,
    },
    Disconnect {
        player: PlayerId,
        conn: u64,
    },
    Stall {
        generation: u64,
    },
    BotTick {
        generation: u64,
    },
}

#[derive(Clone)]
pub struct RoomHandle {
    pub tx: mpsc::Sender<RoomMsg>,
}

struct Seat {
    id: PlayerId,
    name: String,
    token: String,
    bot: bool,
    connected: bool,
    conn: u64,
    outbound: Option<mpsc::Sender<ServerMsg>>,
    seen: HashMap<String, ServerMsg>,
    seen_order: VecDeque<String>,
}

struct Room {
    code: String,
    host: PlayerId,
    seats: Vec<Seat>,
    game: Option<Game>,
    log: Vec<String>,
    stall_gen: u64,
    bot_gen: u64,
    stall_deadline: Option<Instant>,
    config: Config,
    rng: StdRng,
}

pub fn spawn_room(code: String, config: Config, hub: Arc<Hub>) -> RoomHandle {
    let (tx, rx) = mpsc::channel(MAILBOX);
    let handle = RoomHandle { tx: tx.clone() };
    tokio::spawn(run_room(code, config, hub, tx, rx));
    handle
}

async fn run_room(
    code: String,
    config: Config,
    hub: Arc<Hub>,
    self_tx: mpsc::Sender<RoomMsg>,
    mut rx: mpsc::Receiver<RoomMsg>,
) {
    let mut room = Room {
        code: code.clone(),
        host: PlayerId(0),
        seats: Vec::new(),
        game: None,
        log: Vec::new(),
        stall_gen: 0,
        bot_gen: 0,
        stall_deadline: None,
        config,
        rng: StdRng::from_entropy(),
    };

    while let Some(msg) = rx.recv().await {
        match msg {
            RoomMsg::Handshake {
                msg,
                outbound,
                conn,
                reply,
            } => {
                let command_id = msg.command_id().to_string();
                let result = room.handshake(msg, outbound.clone(), conn);
                if let Ok(seated) = &result {
                    let _ = outbound
                        .send(ServerMsg::Welcome {
                            command_id,
                            player_id: seated.player.wire(),
                            token: seated.token.clone(),
                            code: seated.code.clone(),
                            invite_path: format!("/r/{}", seated.code),
                        })
                        .await;
                }
                let ok = result.is_ok();
                let _ = reply.send(result);
                if ok {
                    room.after_change(&self_tx);
                }
            }
            RoomMsg::Command { player, msg, reply } => {
                let out = room.command(player, msg);
                let _ = reply.send(out);
                room.after_change(&self_tx);
            }
            RoomMsg::Disconnect { player, conn } => {
                room.disconnect(player, conn);
                room.after_change(&self_tx);
            }
            RoomMsg::Stall { generation } => {
                if generation == room.stall_gen {
                    room.auto_stall();
                    room.after_change(&self_tx);
                }
            }
            RoomMsg::BotTick { generation } => {
                if generation == room.bot_gen {
                    room.play_bots();
                    room.after_change(&self_tx);
                }
            }
        }
        if room.seats.iter().all(|s| s.bot || !s.connected)
            && room.game.is_none()
            && room.seats.iter().all(|s| s.bot)
        {
            break;
        }
        if room.seats.is_empty() {
            break;
        }
    }
    hub.remove(&code);
}

impl Room {
    fn handshake(
        &mut self,
        msg: ClientMsg,
        outbound: mpsc::Sender<ServerMsg>,
        conn: u64,
    ) -> Result<Seated, ServerMsg> {
        match msg {
            ClientMsg::Create { name, command_id } => {
                let name = clean_name(&name).map_err(|e| ServerMsg::error(&command_id, e, e))?;
                if !self.seats.is_empty() {
                    return Err(ServerMsg::error(
                        command_id,
                        "room_exists",
                        "room already seated",
                    ));
                }
                let id = self.add_seat(name, false, outbound, conn);
                self.host = id;
                Ok(self.seated(id))
            }
            ClientMsg::Join {
                name, command_id, ..
            } => {
                if self.game.is_some() {
                    return Err(ServerMsg::error(
                        command_id,
                        "already_started",
                        "game already started",
                    ));
                }
                if self.seats.len() >= 6 {
                    return Err(ServerMsg::error(command_id, "room_full", "room is full"));
                }
                let name = clean_name(&name).map_err(|e| ServerMsg::error(&command_id, e, e))?;
                let id = self.add_seat(name, false, outbound, conn);
                Ok(self.seated(id))
            }
            ClientMsg::Reconnect {
                token, command_id, ..
            } => {
                let Some(seat) = self.seats.iter_mut().find(|s| s.token == token && !s.bot) else {
                    return Err(ServerMsg::error(command_id, "bad_token", "unknown session"));
                };
                seat.connected = true;
                seat.conn = conn;
                seat.outbound = Some(outbound);
                let id = seat.id;
                Ok(self.seated(id))
            }
            _ => Err(ServerMsg::error(
                msg.command_id().to_string(),
                "handshake_required",
                "create, join, or reconnect first",
            )),
        }
    }

    fn add_seat(
        &mut self,
        name: String,
        bot: bool,
        outbound: mpsc::Sender<ServerMsg>,
        conn: u64,
    ) -> PlayerId {
        let id = PlayerId(self.seats.len() as u8);
        let token = format!("{:032x}", self.rng.gen::<u128>());
        self.seats.push(Seat {
            id,
            name,
            token,
            bot,
            connected: !bot,
            conn,
            outbound: if bot { None } else { Some(outbound) },
            seen: HashMap::new(),
            seen_order: VecDeque::new(),
        });
        id
    }

    fn command(&mut self, player: PlayerId, msg: ClientMsg) -> ServerMsg {
        let command_id = msg.command_id().to_string();
        if let Some(seat) = self.seat_mut(player) {
            if let Some(prev) = seat.seen.get(&command_id) {
                return prev.clone();
            }
        }
        let result = self.apply_command(player, &msg);
        let reply = match result {
            Ok(()) => ServerMsg::Ack {
                command_id: command_id.clone(),
            },
            Err((code, message)) => ServerMsg::error(&command_id, code, message),
        };
        if let Some(seat) = self.seat_mut(player) {
            remember(seat, command_id, reply.clone());
        }
        reply
    }

    fn apply_command(
        &mut self,
        player: PlayerId,
        msg: &ClientMsg,
    ) -> Result<(), (&'static str, String)> {
        match msg {
            ClientMsg::Start { .. } => self.start(player),
            ClientMsg::AddBot { .. } => self.add_bot(player),
            ClientMsg::RemoveBot { player_id, .. } => self.remove_bot(player, player_id),
            ClientMsg::Rematch { .. } => self.rematch(player),
            ClientMsg::Leave { .. } => self.leave(player),
            ClientMsg::Act { .. }
            | ClientMsg::Pass { .. }
            | ClientMsg::Challenge { .. }
            | ClientMsg::Block { .. }
            | ClientMsg::Prove { .. }
            | ClientMsg::Concede { .. }
            | ClientMsg::LoseInfluence { .. }
            | ClientMsg::Exchange { .. } => {
                let cmd = to_command(msg).map_err(|e| (e, e.to_string()))?;
                self.game_command(player, cmd)
            }
            ClientMsg::Create { .. } | ClientMsg::Join { .. } | ClientMsg::Reconnect { .. } => {
                Err(("already_seated", "already in a room".into()))
            }
        }
    }

    fn start(&mut self, player: PlayerId) -> Result<(), (&'static str, String)> {
        self.require_host(player)?;
        if self.game.is_some() {
            return Err(("already_started", "game already started".into()));
        }
        if self.seats.len() < 2 {
            return Err(("need_players", "need at least 2 players".into()));
        }
        self.deal();
        Ok(())
    }

    fn rematch(&mut self, player: PlayerId) -> Result<(), (&'static str, String)> {
        self.require_host(player)?;
        match &self.game {
            Some(game) if matches!(game.phase, Phase::GameOver { .. }) => {}
            Some(_) => return Err(("not_over", "game is still running".into())),
            None => return Err(("not_started", "no game to rematch".into())),
        }
        self.deal();
        Ok(())
    }

    fn deal(&mut self) {
        let seed = self.rng.gen::<u64>();
        let game = Game::new(self.seats.len(), seed).expect("seat count");
        self.log
            .push(format!("game started with {} players", self.seats.len()));
        self.game = Some(game);
    }

    fn add_bot(&mut self, player: PlayerId) -> Result<(), (&'static str, String)> {
        self.require_host(player)?;
        if self.game.is_some() {
            return Err(("already_started", "cannot add bots after start".into()));
        }
        if self.seats.len() >= 6 {
            return Err(("room_full", "room is full".into()));
        }
        let n = self.seats.iter().filter(|s| s.bot).count() + 1;
        let (tx, _rx) = mpsc::channel(1);
        self.add_seat(format!("Bot {n}"), true, tx, 0);
        Ok(())
    }

    fn remove_bot(&mut self, player: PlayerId, target: &str) -> Result<(), (&'static str, String)> {
        self.require_host(player)?;
        if self.game.is_some() {
            return Err(("already_started", "cannot remove bots after start".into()));
        }
        let id = parse_player(target).map_err(|e| (e, e.to_string()))?;
        let idx = self
            .seats
            .iter()
            .position(|s| s.id == id && s.bot)
            .ok_or(("not_bot", "seat is not a bot".to_string()))?;
        self.seats.remove(idx);
        self.reindex();
        Ok(())
    }

    fn leave(&mut self, player: PlayerId) -> Result<(), (&'static str, String)> {
        if self.game.is_some() {
            self.disconnect(player, self.seat(player).map(|s| s.conn).unwrap_or(0));
            return Ok(());
        }
        if let Some(idx) = self.seats.iter().position(|s| s.id == player) {
            self.seats.remove(idx);
            self.reindex();
            if !self.seats.iter().any(|s| s.id == self.host) {
                if let Some(next) = self.seats.iter().find(|s| !s.bot) {
                    self.host = next.id;
                }
            }
        }
        Ok(())
    }

    fn game_command(
        &mut self,
        player: PlayerId,
        cmd: Command,
    ) -> Result<(), (&'static str, String)> {
        let game = self
            .game
            .as_mut()
            .ok_or(("not_started", "game has not started".to_string()))?;
        let events = game
            .apply(player, cmd)
            .map_err(|e| (e.code(), e.code().to_string()))?;
        self.record(events);
        Ok(())
    }

    fn record(&mut self, events: Vec<Event>) {
        for event in events {
            self.log.push(format_event(&self.seats, event));
        }
        if self.log.len() > 80 {
            let extra = self.log.len() - 80;
            self.log.drain(0..extra);
        }
    }

    fn require_host(&self, player: PlayerId) -> Result<(), (&'static str, String)> {
        if player == self.host {
            Ok(())
        } else {
            Err(("not_host", "only the host can do that".into()))
        }
    }

    fn disconnect(&mut self, player: PlayerId, conn: u64) {
        if let Some(seat) = self.seat_mut(player) {
            if seat.conn != conn {
                return;
            }
            seat.connected = false;
            seat.outbound = None;
        }
        if player == self.host {
            if let Some(next) = self
                .seats
                .iter()
                .find(|s| !s.bot && s.connected && s.id != player)
            {
                self.host = next.id;
                self.log.push(format!("host transferred to {}", next.name));
            }
        }
    }

    fn reindex(&mut self) {
        let host_token = self
            .seats
            .iter()
            .find(|s| s.id == self.host)
            .map(|s| s.token.clone());
        for (i, seat) in self.seats.iter_mut().enumerate() {
            seat.id = PlayerId(i as u8);
        }
        if let Some(token) = host_token {
            if let Some(seat) = self.seats.iter().find(|s| s.token == token) {
                self.host = seat.id;
                return;
            }
        }
        self.host = self
            .seats
            .iter()
            .find(|s| !s.bot)
            .map(|s| s.id)
            .unwrap_or(PlayerId(0));
    }

    fn seated(&self, player: PlayerId) -> Seated {
        let seat = self.seat(player).expect("seat");
        Seated {
            player,
            token: seat.token.clone(),
            code: self.code.clone(),
        }
    }

    fn after_change(&mut self, self_tx: &mpsc::Sender<RoomMsg>) {
        self.play_bots_if_ready(self_tx);
        self.arm_stall(self_tx);
        self.broadcast();
    }

    fn play_bots_if_ready(&mut self, self_tx: &mpsc::Sender<RoomMsg>) {
        if self.config.bot_delay.is_zero() {
            self.play_bots();
        } else if self.bot_needs_turn() {
            self.bot_gen += 1;
            let generation = self.bot_gen;
            let tx = self_tx.clone();
            let delay = self.config.bot_delay;
            tokio::spawn(async move {
                tokio::time::sleep(delay).await;
                let _ = tx.send(RoomMsg::BotTick { generation }).await;
            });
        }
    }

    fn bot_needs_turn(&self) -> bool {
        let Some(game) = &self.game else {
            return false;
        };
        self.seats
            .iter()
            .any(|s| s.bot && bot::decide(game, s.id, &mut StdRng::seed_from_u64(1)).is_some())
    }

    fn play_bots(&mut self) {
        for _ in 0..64 {
            let Some(game) = self.game.as_ref() else {
                return;
            };
            if matches!(game.phase, Phase::GameOver { .. }) {
                return;
            }
            let mut acted = false;
            let bots: Vec<PlayerId> = self.seats.iter().filter(|s| s.bot).map(|s| s.id).collect();
            for id in bots {
                let Some(game) = self.game.as_ref() else {
                    return;
                };
                if let Some(cmd) = bot::decide(game, id, &mut self.rng) {
                    if self.game_command(id, cmd).is_ok() {
                        acted = true;
                    }
                }
            }
            if !acted {
                return;
            }
        }
    }

    fn arm_stall(&mut self, self_tx: &mpsc::Sender<RoomMsg>) {
        self.stall_gen += 1;
        if !self.human_decision_pending() {
            self.stall_deadline = None;
            return;
        }
        let generation = self.stall_gen;
        let stall = self.config.stall;
        self.stall_deadline = Some(Instant::now() + stall);
        let tx = self_tx.clone();
        tokio::spawn(async move {
            tokio::time::sleep(stall).await;
            let _ = tx.send(RoomMsg::Stall { generation }).await;
        });
    }

    fn human_decision_pending(&self) -> bool {
        let Some(game) = &self.game else {
            return false;
        };
        if matches!(game.phase, Phase::GameOver { .. }) {
            return false;
        }
        self.seats.iter().any(|s| {
            !s.bot
                && (game.auto_command(s.id).is_some()
                    || matches!(&game.phase, Phase::AwaitAction { actor } if *actor == s.id))
        })
    }

    fn auto_stall(&mut self) {
        let Some(game) = self.game.as_ref() else {
            return;
        };
        let pending: Vec<PlayerId> = self
            .seats
            .iter()
            .filter(|s| !s.bot)
            .map(|s| s.id)
            .filter(|id| game.auto_command(*id).is_some())
            .collect();
        for id in pending {
            if let Some(game) = self.game.as_ref() {
                if let Some(cmd) = game.auto_command(id) {
                    let _ = self.game_command(id, cmd);
                }
            }
        }
        self.log
            .push("stall timer auto-resolved pending decisions".into());
    }

    fn broadcast(&self) {
        for seat in &self.seats {
            if let Some(tx) = &seat.outbound {
                let snap = self.snapshot_for(seat.id);
                let _ = tx.try_send(ServerMsg::Snapshot {
                    view: Box::new(snap),
                });
            }
        }
    }

    fn snapshot_for(&self, viewer: PlayerId) -> RoomSnapshot {
        let winner = self.game.as_ref().and_then(|g| match g.phase {
            Phase::GameOver { winner } => Some(winner.wire()),
            _ => None,
        });
        RoomSnapshot {
            code: self.code.clone(),
            invite_path: format!("/r/{}", self.code),
            you: viewer.wire(),
            host_id: self.host.wire(),
            started: self.game.is_some(),
            seats: self
                .seats
                .iter()
                .map(|s| SeatView {
                    id: s.id.wire(),
                    name: s.name.clone(),
                    bot: s.bot,
                    connected: s.connected || s.bot,
                    host: s.id == self.host,
                })
                .collect(),
            game: self.game.as_ref().map(|g| project(g, viewer)),
            log: self.log.clone(),
            stall_ms_left: self
                .stall_deadline
                .map(|d| d.saturating_duration_since(Instant::now()).as_millis() as u64),
            winner,
        }
    }

    fn seat(&self, id: PlayerId) -> Option<&Seat> {
        self.seats.iter().find(|s| s.id == id)
    }

    fn seat_mut(&mut self, id: PlayerId) -> Option<&mut Seat> {
        self.seats.iter_mut().find(|s| s.id == id)
    }
}

fn remember(seat: &mut Seat, command_id: String, reply: ServerMsg) {
    if seat.seen.len() >= SEEN_CAP {
        if let Some(old) = seat.seen_order.pop_front() {
            seat.seen.remove(&old);
        }
    }
    seat.seen_order.push_back(command_id.clone());
    seat.seen.insert(command_id, reply);
}

fn clean_name(name: &str) -> Result<String, &'static str> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.len() > 24 {
        Err("bad_name")
    } else {
        Ok(trimmed.to_string())
    }
}

fn format_event(seats: &[Seat], event: Event) -> String {
    let name = |id: PlayerId| {
        seats
            .iter()
            .find(|s| s.id == id)
            .map(|s| s.name.clone())
            .unwrap_or_else(|| id.wire())
    };
    match event {
        Event::Acted { actor, action } => format!("{} acted {:?}", name(actor), action),
        Event::Challenged {
            challenger,
            claimant,
        } => format!("{} challenged {}", name(challenger), name(claimant)),
        Event::Passed { player } => format!("{} passed", name(player)),
        Event::Blocked { blocker, claim } => {
            format!("{} blocked with {}", name(blocker), claim.as_str())
        }
        Event::Proved { claimant, role } => format!("{} proved {}", name(claimant), role.as_str()),
        Event::Conceded { claimant } => format!("{} conceded", name(claimant)),
        Event::LostInfluence { player, role } => {
            format!("{} lost {}", name(player), role.as_str())
        }
        Event::Exchanged { actor } => format!("{} exchanged cards", name(actor)),
        Event::Won { winner } => format!("{} wins", name(winner)),
    }
}

pub fn new_conn_id() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}
