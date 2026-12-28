use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use dashmap::DashMap;
use parking_lot::Mutex;
use serde::Serialize;
use tokio::sync::mpsc::UnboundedSender;

use coup_core::{
    apply, encode_server, new_game, project, ClientMsg, Codec, Command, Game, ServerMsg,
};

#[derive(Clone, Copy, Debug)]
pub enum LockMode {
    Global,
    PerRoom,
}

pub enum Outbound {
    Text(String),
    Binary(Vec<u8>),
}

struct Conn {
    tx: UnboundedSender<Outbound>,
    codec: Mutex<Codec>,
    room: Mutex<Option<String>>,
    seat: Mutex<Option<u8>>,
}

struct Seat {
    conn: Option<u64>,
    name: String,
}

struct Room {
    seats_n: u8,
    seed: u64,
    seats: Vec<Seat>,
    game: Option<Game>,
}

pub struct Hub {
    lock_mode: LockMode,
    default_codec: Codec,
    next_conn: AtomicU64,
    conns: DashMap<u64, Arc<Conn>>,
    rooms: DashMap<String, Arc<Mutex<Room>>>,
    global: Mutex<()>,
    rooms_created: AtomicU64,
    actions: AtomicU64,
}

#[derive(Serialize)]
pub struct Metrics {
    pub rooms: usize,
    pub connections: usize,
    pub rooms_created: u64,
    pub actions: u64,
    pub rss_kb: u64,
    pub lock: &'static str,
    pub codec: &'static str,
}

impl Hub {
    pub fn new(lock_mode: LockMode, default_codec: Codec) -> Self {
        Self {
            lock_mode,
            default_codec,
            next_conn: AtomicU64::new(1),
            conns: DashMap::new(),
            rooms: DashMap::new(),
            global: Mutex::new(()),
            rooms_created: AtomicU64::new(0),
            actions: AtomicU64::new(0),
        }
    }

    pub fn connect(&self, tx: UnboundedSender<Outbound>) -> u64 {
        let id = self.next_conn.fetch_add(1, Ordering::Relaxed);
        self.conns.insert(
            id,
            Arc::new(Conn {
                tx,
                codec: Mutex::new(self.default_codec),
                room: Mutex::new(None),
                seat: Mutex::new(None),
            }),
        );
        id
    }

    pub fn disconnect(&self, conn_id: u64) {
        if let Some((_, conn)) = self.conns.remove(&conn_id) {
            let room_id = conn.room.lock().clone();
            let seat = *conn.seat.lock();
            if let (Some(room_id), Some(seat)) = (room_id, seat) {
                if let Some(room) = self.rooms.get(&room_id) {
                    let mut room = room.lock();
                    if let Some(s) = room.seats.get_mut(seat as usize) {
                        if s.conn == Some(conn_id) {
                            s.conn = None;
                        }
                    }
                }
            }
        }
    }

    pub fn send_to(&self, conn_id: u64, codec: Codec, msg: &ServerMsg) -> anyhow::Result<()> {
        let conn = self
            .conns
            .get(&conn_id)
            .ok_or_else(|| anyhow::anyhow!("gone"))?;
        *conn.codec.lock() = codec;
        send_conn(&conn, codec, msg)
    }

    pub fn handle(&self, conn_id: u64, msg: ClientMsg) -> anyhow::Result<()> {
        match self.lock_mode {
            LockMode::Global => {
                let _g = self.global.lock();
                self.handle_locked(conn_id, msg)
            }
            LockMode::PerRoom => self.handle_locked(conn_id, msg),
        }
    }

    fn handle_locked(&self, conn_id: u64, msg: ClientMsg) -> anyhow::Result<()> {
        match msg {
            ClientMsg::Create {
                name,
                room,
                seats,
                seed,
            } => self.create(conn_id, name, room, seats, seed),
            ClientMsg::Join { name, room } => self.join(conn_id, name, room),
            ClientMsg::Start => self.start(conn_id),
            ClientMsg::Cmd { cmd } => self.cmd(conn_id, cmd),
            ClientMsg::Ping { nonce } => {
                let codec = self.codec_of(conn_id);
                self.send_to(conn_id, codec, &ServerMsg::Pong { nonce })
            }
        }
    }

    fn create(
        &self,
        conn_id: u64,
        name: String,
        room_id: String,
        seats: u8,
        seed: u64,
    ) -> anyhow::Result<()> {
        if !(2..=6).contains(&seats) {
            anyhow::bail!("seats must be 2 to 6");
        }
        if self.rooms.contains_key(&room_id) {
            anyhow::bail!("room exists");
        }
        let mut seats_v = Vec::with_capacity(seats as usize);
        seats_v.push(Seat {
            conn: Some(conn_id),
            name,
        });
        for _ in 1..seats {
            seats_v.push(Seat {
                conn: None,
                name: String::new(),
            });
        }
        let room = Room {
            seats_n: seats,
            seed,
            seats: seats_v,
            game: None,
        };
        self.rooms
            .insert(room_id.clone(), Arc::new(Mutex::new(room)));
        self.rooms_created.fetch_add(1, Ordering::Relaxed);
        self.bind_conn(conn_id, &room_id, 0);
        let codec = self.codec_of(conn_id);
        self.send_to(
            conn_id,
            codec,
            &ServerMsg::Hello {
                player: 0,
                room: room_id.clone(),
                seats,
            },
        )?;
        self.broadcast_lobby(&room_id)?;
        Ok(())
    }

    fn join(&self, conn_id: u64, name: String, room_id: String) -> anyhow::Result<()> {
        let room = self
            .rooms
            .get(&room_id)
            .ok_or_else(|| anyhow::anyhow!("no room"))?
            .clone();
        let seat;
        let seats_n;
        {
            let mut room = room.lock();
            if room.game.is_some() {
                anyhow::bail!("already started");
            }
            let idx = room
                .seats
                .iter()
                .position(|s| s.conn.is_none() && s.name.is_empty())
                .ok_or_else(|| anyhow::anyhow!("room full"))?;
            room.seats[idx] = Seat {
                conn: Some(conn_id),
                name,
            };
            seat = idx as u8;
            seats_n = room.seats_n;
        }
        self.bind_conn(conn_id, &room_id, seat);
        let codec = self.codec_of(conn_id);
        self.send_to(
            conn_id,
            codec,
            &ServerMsg::Hello {
                player: seat,
                room: room_id.clone(),
                seats: seats_n,
            },
        )?;
        self.broadcast_lobby(&room_id)?;
        Ok(())
    }

    fn start(&self, conn_id: u64) -> anyhow::Result<()> {
        let (room_id, seat) = self.room_seat(conn_id)?;
        if seat != 0 {
            anyhow::bail!("only host starts");
        }
        let room = self.rooms.get(&room_id).unwrap().clone();
        {
            let mut room = room.lock();
            if room.seats.iter().any(|s| s.conn.is_none()) {
                anyhow::bail!("waiting for players");
            }
            if let Some(game) = &room.game {
                if !matches!(game.phase, coup_core::Phase::GameOver { .. }) {
                    anyhow::bail!("already started");
                }
                room.seed = room.seed.wrapping_add(1);
            }
            room.game = Some(new_game(room.seats_n as usize, room.seed));
        }
        self.broadcast_state(&room_id)?;
        Ok(())
    }

    fn cmd(&self, conn_id: u64, cmd: Command) -> anyhow::Result<()> {
        let (room_id, seat) = self.room_seat(conn_id)?;
        let room = self
            .rooms
            .get(&room_id)
            .ok_or_else(|| anyhow::anyhow!("no room"))?
            .clone();
        {
            let mut room = room.lock();
            let game = room
                .game
                .as_mut()
                .ok_or_else(|| anyhow::anyhow!("not started"))?;
            apply(game, seat, cmd).map_err(|e| anyhow::anyhow!(e.to_string()))?;
        }
        self.actions.fetch_add(1, Ordering::Relaxed);
        self.broadcast_state(&room_id)?;
        Ok(())
    }

    fn broadcast_lobby(&self, room_id: &str) -> anyhow::Result<()> {
        let room = self.rooms.get(room_id).unwrap().clone();
        let (seated, seats, started, conns) = {
            let room = room.lock();
            let seated = room.seats.iter().filter(|s| s.conn.is_some()).count() as u8;
            let conns: Vec<(u64, u8)> = room
                .seats
                .iter()
                .enumerate()
                .filter_map(|(i, s)| s.conn.map(|c| (c, i as u8)))
                .collect();
            (seated, room.seats_n, room.game.is_some(), conns)
        };
        for (conn, _) in conns {
            let codec = self.codec_of(conn);
            let _ = self.send_to(
                conn,
                codec,
                &ServerMsg::Lobby {
                    room: room_id.to_string(),
                    seated,
                    seats,
                    started,
                },
            );
        }
        Ok(())
    }

    fn broadcast_state(&self, room_id: &str) -> anyhow::Result<()> {
        let room = self.rooms.get(room_id).unwrap().clone();
        let payloads: Vec<(u64, ServerMsg)> = {
            let room = room.lock();
            let game = room.game.as_ref().unwrap();
            room.seats
                .iter()
                .enumerate()
                .filter_map(|(i, s)| {
                    s.conn.map(|c| {
                        (
                            c,
                            ServerMsg::State {
                                view: project(game, i as u8),
                            },
                        )
                    })
                })
                .collect()
        };
        for (conn, msg) in payloads {
            let codec = self.codec_of(conn);
            let _ = self.send_to(conn, codec, &msg);
        }
        Ok(())
    }

    fn bind_conn(&self, conn_id: u64, room: &str, seat: u8) {
        if let Some(conn) = self.conns.get(&conn_id) {
            *conn.room.lock() = Some(room.to_string());
            *conn.seat.lock() = Some(seat);
        }
    }

    fn room_seat(&self, conn_id: u64) -> anyhow::Result<(String, u8)> {
        let conn = self
            .conns
            .get(&conn_id)
            .ok_or_else(|| anyhow::anyhow!("gone"))?;
        let room = conn
            .room
            .lock()
            .clone()
            .ok_or_else(|| anyhow::anyhow!("not in room"))?;
        let seat = conn.seat.lock().ok_or_else(|| anyhow::anyhow!("no seat"))?;
        Ok((room, seat))
    }

    fn codec_of(&self, conn_id: u64) -> Codec {
        self.conns
            .get(&conn_id)
            .map(|c| *c.codec.lock())
            .unwrap_or(self.default_codec)
    }

    pub fn metrics(&self) -> Metrics {
        Metrics {
            rooms: self.rooms.len(),
            connections: self.conns.len(),
            rooms_created: self.rooms_created.load(Ordering::Relaxed),
            actions: self.actions.load(Ordering::Relaxed),
            rss_kb: rss_kb(),
            lock: match self.lock_mode {
                LockMode::Global => "global",
                LockMode::PerRoom => "per-room",
            },
            codec: self.default_codec.as_str(),
        }
    }
}

fn send_conn(conn: &Conn, codec: Codec, msg: &ServerMsg) -> anyhow::Result<()> {
    let bytes = encode_server(codec, msg).map_err(|e| anyhow::anyhow!(e))?;
    let out = match codec {
        Codec::Json => Outbound::Text(String::from_utf8(bytes).unwrap_or_default()),
        Codec::Bin => Outbound::Binary(bytes),
    };
    conn.tx
        .send(out)
        .map_err(|_| anyhow::anyhow!("client dropped"))?;
    Ok(())
}

fn rss_kb() -> u64 {
    let Ok(status) = std::fs::read_to_string("/proc/self/status") else {
        return 0;
    };
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            return rest
                .split_whitespace()
                .next()
                .and_then(|n| n.parse().ok())
                .unwrap_or(0);
        }
    }
    0
}
