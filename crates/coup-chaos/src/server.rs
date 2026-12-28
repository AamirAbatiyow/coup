use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::sync::Arc;

use futures_util::{SinkExt, StreamExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{watch, Mutex};
use tokio_tungstenite::accept_async;
use tokio_tungstenite::tungstenite::protocol::Message;

use crate::engine::Game;
use crate::protocol::{decode_client, encode_server, ClientMsg, ServerMsg};

#[derive(Clone)]
pub struct GameServer {
    pub listen: SocketAddr,
    shutdown: watch::Sender<bool>,
    inner: Arc<Mutex<Hub>>,
}

struct Hub {
    rooms: HashMap<String, Room>,
    next_session: u64,
    next_conn: u64,
}

struct Room {
    expected: u8,
    seed: u64,
    seats: Vec<Seat>,
    game: Option<Game>,
    seq: u64,
}

struct Seat {
    name: String,
    session: String,
    conn_id: u64,
    tx: Option<tokio::sync::mpsc::UnboundedSender<String>>,
    seen: HashSet<String>,
}

impl GameServer {
    pub async fn bind(listen: SocketAddr) -> Result<Self, String> {
        let listener = TcpListener::bind(listen)
            .await
            .map_err(|e| format!("server bind {listen}: {e}"))?;
        let local = listener.local_addr().map_err(|e| e.to_string())?;
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let inner = Arc::new(Mutex::new(Hub {
            rooms: HashMap::new(),
            next_session: 1,
            next_conn: 1,
        }));
        tokio::spawn(accept_loop(listener, inner.clone(), shutdown_rx));
        Ok(Self {
            listen: local,
            shutdown: shutdown_tx,
            inner,
        })
    }

    pub fn ws_url(&self) -> String {
        format!("ws://{}", self.listen)
    }

    pub fn shutdown(&self) {
        let _ = self.shutdown.send(true);
    }

    pub async fn oracle(&self, room: &str) -> Option<Game> {
        let hub = self.inner.lock().await;
        hub.rooms.get(room).and_then(|r| r.game.clone())
    }

    pub async fn seq(&self, room: &str) -> u64 {
        let hub = self.inner.lock().await;
        hub.rooms.get(room).map(|r| r.seq).unwrap_or(0)
    }
}

async fn accept_loop(
    listener: TcpListener,
    inner: Arc<Mutex<Hub>>,
    mut shutdown: watch::Receiver<bool>,
) {
    loop {
        tokio::select! {
            _ = shutdown.changed() => {
                if *shutdown.borrow() {
                    break;
                }
            }
            accepted = listener.accept() => {
                let Ok((stream, _)) = accepted else { continue };
                let inner = inner.clone();
                tokio::spawn(async move {
                    let _ = handle_conn(stream, inner).await;
                });
            }
        }
    }
}

async fn handle_conn(stream: TcpStream, inner: Arc<Mutex<Hub>>) -> Result<(), String> {
    let ws = accept_async(stream)
        .await
        .map_err(|e| format!("server handshake: {e}"))?;
    let (mut sink, mut stream) = ws.split();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let writer = tokio::spawn(async move {
        while let Some(text) = rx.recv().await {
            if sink.send(Message::Text(text)).await.is_err() {
                break;
            }
        }
        let _ = sink.send(Message::Close(None)).await;
    });

    let conn_id = {
        let mut hub = inner.lock().await;
        let id = hub.next_conn;
        hub.next_conn += 1;
        id
    };

    let mut bound: Option<(String, u8, String)> = None;
    while let Some(msg) = stream.next().await {
        let msg = match msg {
            Ok(m) => m,
            Err(_) => break,
        };
        let text = match msg {
            Message::Text(t) => t,
            Message::Close(_) => break,
            Message::Ping(_) | Message::Pong(_) | Message::Binary(_) | Message::Frame(_) => {
                continue
            }
        };
        let parsed = match decode_client(&text) {
            Ok(m) => m,
            Err(e) => {
                let _ = tx.send(encode_server(&ServerMsg::Error { message: e }));
                continue;
            }
        };
        match parsed {
            ClientMsg::Ping => {
                let _ = tx.send(encode_server(&ServerMsg::Pong));
            }
            ClientMsg::Hello {
                name,
                room,
                players,
                session,
            } => {
                match bind_hello(&inner, &room, &name, players, session, conn_id, tx.clone()).await
                {
                    Ok((player_id, session)) => {
                        bound = Some((room.clone(), player_id, session.clone()));
                        let _ = tx.send(encode_server(&ServerMsg::Welcome {
                            session,
                            player_id,
                            room: room.clone(),
                        }));
                        push_snapshots(&inner, &room).await;
                    }
                    Err(e) => {
                        let _ = tx.send(encode_server(&ServerMsg::Error { message: e }));
                    }
                }
            }
            ClientMsg::Reconnect { session } => {
                match bind_reconnect(&inner, &session, conn_id, tx.clone()).await {
                    Ok((room, player_id)) => {
                        bound = Some((room.clone(), player_id, session.clone()));
                        let _ = tx.send(encode_server(&ServerMsg::Welcome {
                            session,
                            player_id,
                            room: room.clone(),
                        }));
                        push_snapshots(&inner, &room).await;
                    }
                    Err(e) => {
                        let _ = tx.send(encode_server(&ServerMsg::Error { message: e }));
                    }
                }
            }
            ClientMsg::Sync => {
                if let Some((room, player_id, _)) = &bound {
                    send_snapshot_to(&inner, room, *player_id).await;
                }
            }
            ClientMsg::Cmd { command_id, cmd } => {
                let Some((room, player_id, _)) = bound.clone() else {
                    let _ = tx.send(encode_server(&ServerMsg::Error {
                        message: "hello required".into(),
                    }));
                    continue;
                };
                let ack = apply_cmd(&inner, &room, player_id, &command_id, cmd).await;
                let _ = tx.send(encode_server(&ack));
                push_snapshots(&inner, &room).await;
            }
        }
    }

    if let Some((room, player_id, _)) = bound {
        let mut hub = inner.lock().await;
        if let Some(room) = hub.rooms.get_mut(&room) {
            if let Some(seat) = room.seats.get_mut(player_id as usize) {
                if seat.conn_id == conn_id {
                    seat.tx = None;
                }
            }
        }
    }
    writer.abort();
    Ok(())
}

async fn bind_hello(
    inner: &Arc<Mutex<Hub>>,
    room_code: &str,
    name: &str,
    players: Option<u8>,
    session: Option<String>,
    conn_id: u64,
    tx: tokio::sync::mpsc::UnboundedSender<String>,
) -> Result<(u8, String), String> {
    if let Some(session) = session {
        let (room, player_id) = bind_reconnect(inner, &session, conn_id, tx).await?;
        if room != room_code {
            return Err("session room mismatch".into());
        }
        return Ok((player_id, session));
    }
    let mut hub = inner.lock().await;
    if !hub.rooms.contains_key(room_code) {
        let expected = players.unwrap_or(2);
        if !(2..=6).contains(&expected) {
            return Err("players must be 2 to 6".into());
        }
        hub.rooms.insert(
            room_code.to_string(),
            Room {
                expected,
                seed: hash_seed(room_code),
                seats: Vec::new(),
                game: None,
                seq: 0,
            },
        );
    }
    // Re-hello with the same name rebinds the seat. This recovers a dropped
    // welcome frame without requiring the client to already know its session.
    if let Some(room) = hub.rooms.get_mut(room_code) {
        if let Some((idx, seat)) = room
            .seats
            .iter_mut()
            .enumerate()
            .find(|(_, s)| s.name == name)
        {
            if seat.conn_id != conn_id {
                if let Some(old) = seat.tx.take() {
                    let _ = old.send(encode_server(&ServerMsg::Error {
                        message: "session replaced".into(),
                    }));
                }
            }
            seat.conn_id = conn_id;
            seat.tx = Some(tx);
            return Ok((idx as u8, seat.session.clone()));
        }
    }
    let session = format!("s{}", hub.next_session);
    hub.next_session += 1;
    let room = hub.rooms.get_mut(room_code).unwrap();
    if room.game.is_some() {
        return Err("game already started; reconnect with session".into());
    }
    if room.seats.len() as u8 >= room.expected {
        return Err("room is full".into());
    }
    let player_id = room.seats.len() as u8;
    room.seats.push(Seat {
        name: name.to_string(),
        session: session.clone(),
        conn_id,
        tx: Some(tx),
        seen: HashSet::new(),
    });
    maybe_start(room);
    Ok((player_id, session))
}

async fn bind_reconnect(
    inner: &Arc<Mutex<Hub>>,
    session: &str,
    conn_id: u64,
    tx: tokio::sync::mpsc::UnboundedSender<String>,
) -> Result<(String, u8), String> {
    let mut hub = inner.lock().await;
    for (code, room) in hub.rooms.iter_mut() {
        if let Some((idx, seat)) = room
            .seats
            .iter_mut()
            .enumerate()
            .find(|(_, s)| s.session == session)
        {
            if seat.conn_id != conn_id {
                if let Some(old) = seat.tx.take() {
                    let _ = old.send(encode_server(&ServerMsg::Error {
                        message: "session replaced".into(),
                    }));
                }
            }
            seat.conn_id = conn_id;
            seat.tx = Some(tx);
            return Ok((code.clone(), idx as u8));
        }
    }
    Err("unknown session".into())
}

fn maybe_start(room: &mut Room) {
    if room.game.is_some() || (room.seats.len() as u8) < room.expected {
        return;
    }
    let names: Vec<String> = room.seats.iter().map(|s| s.name.clone()).collect();
    if let Ok(game) = Game::new(&names, room.seed) {
        room.game = Some(game);
        room.seq += 1;
    }
}

async fn apply_cmd(
    inner: &Arc<Mutex<Hub>>,
    room_code: &str,
    player_id: u8,
    command_id: &str,
    cmd: crate::engine::Command,
) -> ServerMsg {
    let mut hub = inner.lock().await;
    let Some(room) = hub.rooms.get_mut(room_code) else {
        return ServerMsg::Ack {
            command_id: command_id.into(),
            ok: false,
            error: Some("unknown room".into()),
        };
    };
    let Some(seat) = room.seats.get_mut(player_id as usize) else {
        return ServerMsg::Ack {
            command_id: command_id.into(),
            ok: false,
            error: Some("unknown seat".into()),
        };
    };
    if seat.seen.contains(command_id) {
        return ServerMsg::Ack {
            command_id: command_id.into(),
            ok: true,
            error: None,
        };
    }
    let Some(game) = room.game.as_mut() else {
        return ServerMsg::Ack {
            command_id: command_id.into(),
            ok: false,
            error: Some("game not started".into()),
        };
    };
    match game.apply(player_id, cmd) {
        Ok(()) => {
            seat.seen.insert(command_id.to_string());
            room.seq += 1;
            ServerMsg::Ack {
                command_id: command_id.into(),
                ok: true,
                error: None,
            }
        }
        Err(e) => ServerMsg::Ack {
            command_id: command_id.into(),
            ok: false,
            error: Some(e),
        },
    }
}

async fn push_snapshots(inner: &Arc<Mutex<Hub>>, room_code: &str) {
    let hub = inner.lock().await;
    let Some(room) = hub.rooms.get(room_code) else {
        return;
    };
    let Some(game) = room.game.as_ref() else {
        return;
    };
    for (idx, seat) in room.seats.iter().enumerate() {
        if let Some(tx) = &seat.tx {
            let msg = ServerMsg::Snapshot {
                seq: room.seq,
                view: game.project(idx as u8),
            };
            let _ = tx.send(encode_server(&msg));
        }
    }
}

async fn send_snapshot_to(inner: &Arc<Mutex<Hub>>, room_code: &str, player_id: u8) {
    let hub = inner.lock().await;
    let Some(room) = hub.rooms.get(room_code) else {
        return;
    };
    let Some(game) = room.game.as_ref() else {
        return;
    };
    if let Some(seat) = room.seats.get(player_id as usize) {
        if let Some(tx) = &seat.tx {
            let msg = ServerMsg::Snapshot {
                seq: room.seq,
                view: game.project(player_id),
            };
            let _ = tx.send(encode_server(&msg));
        }
    }
}

fn hash_seed(room: &str) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in room.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    h
}
