use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;

use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, Mutex};
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::tungstenite::http::StatusCode;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_tungstenite::tungstenite::Message;

use crate::config::SecurityConfig;
use crate::error::SecurityError;
use crate::game::Game;
use crate::guard::InboundGuard;
use crate::protocol::{bind_player_id, parse_client_message, ClientMessage};
use crate::replay::ReplayGuard;
use crate::tokens::{constant_time_eq, player_id, room_code, session_token};

#[derive(Clone)]
pub struct BoundServer {
    pub addr: SocketAddr,
    shutdown: Arc<Mutex<Option<tokio::sync::oneshot::Sender<()>>>>,
}

impl BoundServer {
    pub async fn shutdown(&self) {
        if let Some(tx) = self.shutdown.lock().await.take() {
            let _ = tx.send(());
        }
    }
}

struct Seat {
    player_id: String,
    session_token: String,
    tx: Option<mpsc::UnboundedSender<Message>>,
    replay: ReplayGuard,
}

struct Room {
    code: String,
    host_id: String,
    seats: Vec<Seat>,
    game: Game,
}

struct Hub {
    guard: InboundGuard,
    rooms: Mutex<HashMap<String, Room>>,
}

pub async fn bind(addr: SocketAddr, mut config: SecurityConfig) -> std::io::Result<BoundServer> {
    let listener = TcpListener::bind(addr).await?;
    let local = listener.local_addr()?;
    config.allow_origin(format!("http://127.0.0.1:{}", local.port()));
    config.allow_origin(format!("http://localhost:{}", local.port()));
    let hub = Arc::new(Hub {
        guard: InboundGuard::new(config),
        rooms: Mutex::new(HashMap::new()),
    });
    let (tx, mut rx) = tokio::sync::oneshot::channel();
    tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = &mut rx => break,
                accepted = listener.accept() => {
                    match accepted {
                        Ok((stream, peer)) => {
                            let hub = hub.clone();
                            tokio::spawn(async move {
                                let _ = handle_connection(hub, stream, peer).await;
                            });
                        }
                        Err(_) => break,
                    }
                }
            }
        }
    });
    Ok(BoundServer {
        addr: local,
        shutdown: Arc::new(Mutex::new(Some(tx))),
    })
}

async fn handle_connection(
    hub: Arc<Hub>,
    stream: TcpStream,
    peer: SocketAddr,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let ip = peer.ip().to_string();
    let max_frame = hub.guard.config().max_frame_bytes;
    let ws_config = WebSocketConfig {
        max_message_size: Some(max_frame),
        max_frame_size: Some(max_frame),
        ..Default::default()
    };

    let hub_hs = hub.clone();
    let ip_hs = ip.clone();
    let callback = move |req: &Request, response: Response| {
        let origin = req
            .headers()
            .get("origin")
            .and_then(|value| value.to_str().ok());
        match hub_hs.guard.check_handshake(origin, &ip_hs) {
            Ok(()) => Ok(response),
            Err(SecurityError::RateLimited) => Err(handshake_reject(
                StatusCode::TOO_MANY_REQUESTS,
                "rate limited",
            )),
            Err(_) => Err(handshake_reject(StatusCode::FORBIDDEN, "origin rejected")),
        }
    };

    let ws =
        tokio_tungstenite::accept_hdr_async_with_config(stream, callback, Some(ws_config)).await?;

    let (mut write, mut read) = ws.split();
    let (tx, mut rx) = mpsc::unbounded_channel::<Message>();
    let writer = tokio::spawn(async move {
        while let Some(message) = rx.recv().await {
            if write.send(message).await.is_err() {
                break;
            }
        }
    });

    let mut bound: Option<(String, String)> = None;
    while let Some(next) = read.next().await {
        let message = match next {
            Ok(message) => message,
            Err(_) => break,
        };
        match message {
            Message::Ping(payload) => {
                let _ = tx.send(Message::Pong(payload));
            }
            Message::Pong(_) | Message::Frame(_) => {}
            Message::Close(_) => break,
            Message::Binary(_) => {
                let _ = tx.send(Message::Text(
                    error_frame(&SecurityError::Malformed).to_string(),
                ));
            }
            Message::Text(text) => {
                let session_key = bound.as_ref().map(|(_, token)| token.as_str());
                match hub.guard.check_text_frame(&ip, session_key, &text) {
                    Err(err) => {
                        let _ = tx.send(Message::Text(error_frame(&err).to_string()));
                    }
                    Ok(value) => {
                        if let Err(err) = dispatch(&hub, &tx, &mut bound, value).await {
                            let _ = tx.send(Message::Text(error_frame(&err).to_string()));
                        }
                    }
                }
            }
        }
    }

    if let Some((room, player)) = bound {
        let mut rooms = hub.rooms.lock().await;
        if let Some(room) = rooms.get_mut(&room) {
            if let Some(seat) = room.seats.iter_mut().find(|seat| seat.player_id == player) {
                seat.tx = None;
            }
        }
    }
    drop(tx);
    let _ = writer.await;
    Ok(())
}

async fn dispatch(
    hub: &Hub,
    tx: &mpsc::UnboundedSender<Message>,
    bound: &mut Option<(String, String)>,
    value: Value,
) -> Result<(), SecurityError> {
    let message = parse_client_message(&value)?;
    match message {
        ClientMessage::Create { name } => {
            if bound.is_some() {
                return Err(SecurityError::Rejected("already seated".into()));
            }
            let mut rooms = hub.rooms.lock().await;
            let code = unique_room_code(&rooms, hub.guard.config().room_code_len);
            let pid = player_id();
            let token = session_token(hub.guard.config().session_token_bytes);
            let mut game = Game::lobby();
            game.add_player(pid.clone(), name)?;
            let room = Room {
                code: code.clone(),
                host_id: pid.clone(),
                seats: vec![Seat {
                    player_id: pid.clone(),
                    session_token: token.clone(),
                    tx: Some(tx.clone()),
                    replay: ReplayGuard::default(),
                }],
                game,
            };
            rooms.insert(code.clone(), room);
            *bound = Some((code.clone(), token.clone()));
            send_welcome(tx, &pid, &token, &code);
            broadcast_locked(rooms.get(&code).unwrap());
            Ok(())
        }
        ClientMessage::Join { room, name } => {
            if bound.is_some() {
                return Err(SecurityError::Rejected("already seated".into()));
            }
            let mut rooms = hub.rooms.lock().await;
            let room_state = rooms
                .get_mut(&room)
                .ok_or(SecurityError::Rejected("no room".into()))?;
            let pid = player_id();
            let token = session_token(hub.guard.config().session_token_bytes);
            room_state.game.add_player(pid.clone(), name)?;
            room_state.seats.push(Seat {
                player_id: pid.clone(),
                session_token: token.clone(),
                tx: Some(tx.clone()),
                replay: ReplayGuard::default(),
            });
            *bound = Some((room.clone(), token.clone()));
            send_welcome(tx, &pid, &token, &room);
            broadcast_locked(room_state);
            Ok(())
        }
        ClientMessage::Hello {
            session_token: presented,
        } => {
            let mut rooms = hub.rooms.lock().await;
            let found = find_session(&rooms, &presented)?;
            let (code, pid, token) = found;
            let room_state = rooms.get_mut(&code).unwrap();
            if let Some(seat) = room_state
                .seats
                .iter_mut()
                .find(|seat| seat.player_id == pid)
            {
                seat.tx = Some(tx.clone());
            }
            *bound = Some((code.clone(), token.clone()));
            send_welcome(tx, &pid, &token, &code);
            broadcast_locked(room_state);
            Ok(())
        }
        ClientMessage::Start { command_id } => {
            let (code, token) = bound.clone().ok_or(SecurityError::Unauthorized)?;
            let mut rooms = hub.rooms.lock().await;
            let room_state = rooms.get_mut(&code).ok_or(SecurityError::Unauthorized)?;
            let host_id = room_state.host_id.clone();
            let seat = seat_by_token_mut(room_state, &token)?;
            seat.replay.accept(&command_id)?;
            if seat.player_id != host_id {
                return Err(SecurityError::Unauthorized);
            }
            room_state.game.start()?;
            broadcast_locked(room_state);
            Ok(())
        }
        ClientMessage::Command {
            command_id,
            player_id: claimed,
            command,
        } => {
            let (code, token) = bound.clone().ok_or(SecurityError::Unauthorized)?;
            let mut rooms = hub.rooms.lock().await;
            let room_state = rooms.get_mut(&code).ok_or(SecurityError::Unauthorized)?;
            let session_player = {
                let seat = seat_by_token_mut(room_state, &token)?;
                bind_player_id(claimed.as_deref(), &seat.player_id)?;
                seat.replay.accept(&command_id)?;
                seat.player_id.clone()
            };
            room_state.game.apply(&session_player, &command)?;
            broadcast_locked(room_state);
            Ok(())
        }
    }
}

fn unique_room_code(rooms: &HashMap<String, Room>, len: usize) -> String {
    loop {
        let code = room_code(len);
        if !rooms.contains_key(&code) {
            return code;
        }
    }
}

fn find_session(
    rooms: &HashMap<String, Room>,
    presented: &str,
) -> Result<(String, String, String), SecurityError> {
    for room in rooms.values() {
        for seat in &room.seats {
            if constant_time_eq(&seat.session_token, presented) {
                return Ok((
                    room.code.clone(),
                    seat.player_id.clone(),
                    seat.session_token.clone(),
                ));
            }
        }
    }
    Err(SecurityError::Unauthorized)
}

fn seat_by_token_mut<'a>(room: &'a mut Room, token: &str) -> Result<&'a mut Seat, SecurityError> {
    room.seats
        .iter_mut()
        .find(|seat| constant_time_eq(&seat.session_token, token))
        .ok_or(SecurityError::Unauthorized)
}

fn send_welcome(tx: &mpsc::UnboundedSender<Message>, player_id: &str, token: &str, room: &str) {
    let frame = json!({
        "type": "welcome",
        "playerId": player_id,
        "sessionToken": token,
        "room": room,
    });
    let _ = tx.send(Message::Text(frame.to_string()));
}

fn broadcast_locked(room: &Room) {
    for seat in &room.seats {
        if let Some(tx) = &seat.tx {
            let view = room
                .game
                .project(&room.code, &seat.player_id, &room.host_id);
            let frame = json!({ "type": "snapshot", "view": view });
            let _ = tx.send(Message::Text(frame.to_string()));
        }
    }
}

fn error_frame(err: &SecurityError) -> Value {
    json!({
        "type": "error",
        "code": err.code(),
        "message": err.to_string(),
    })
}

fn handshake_reject(status: StatusCode, body: &str) -> ErrorResponse {
    Response::builder()
        .status(status)
        .body(Some(body.to_string()))
        .unwrap()
}
