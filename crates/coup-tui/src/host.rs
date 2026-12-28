use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;

use futures_util::{SinkExt, StreamExt};
use rand::RngCore;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, Mutex};
use tokio_tungstenite::tungstenite::handshake::derive_accept_key;
use tokio_tungstenite::tungstenite::protocol::Role;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::WebSocketStream;

use crate::bot::choose_bot_command;
use crate::engine::{apply, create_game, waiting_on, Game, Phase, SeedRng};
use crate::protocol::{
    encode_server, parse_client_message, valid_name, valid_room_code, ClientMessage, SeatRole,
    ServerMessage,
};
use crate::session::narrate;
use crate::view::{project, SeatInfo};

#[derive(Clone)]
struct Seat {
    id: String,
    name: String,
    connected: bool,
    bot: bool,
}

struct Session {
    token: String,
    room_code: String,
    occupant_id: String,
}

struct Room {
    code: String,
    host_id: String,
    seats: Vec<Seat>,
    game: Option<Game>,
    rng: SeedRng,
    started: bool,
    log: Vec<String>,
    processed: HashMap<String, Result<(), (String, String)>>,
}

struct Hub {
    rooms: HashMap<String, Room>,
    sessions: HashMap<String, Session>,
    sockets: HashMap<String, mpsc::UnboundedSender<String>>,
    seed: u64,
}

impl Hub {
    fn new(seed: u64) -> Self {
        Self {
            rooms: HashMap::new(),
            sessions: HashMap::new(),
            sockets: HashMap::new(),
            seed,
        }
    }

    fn seat_infos(room: &Room) -> Vec<SeatInfo> {
        room.seats
            .iter()
            .map(|seat| SeatInfo {
                id: seat.id.clone(),
                name: seat.name.clone(),
                connected: seat.connected,
                bot: seat.bot,
            })
            .collect()
    }

    fn snapshot_for(room: &Room, viewer: &str) -> crate::protocol::TableSnapshot {
        let seats = Self::seat_infos(room);
        project(crate::view::ViewRequest {
            room_code: &room.code,
            host_id: &room.host_id,
            started: room.started,
            seats: &seats,
            game: room.game.as_ref(),
            log: &room.log,
            viewer_id: Some(viewer),
            role: SeatRole::Player,
        })
    }

    fn broadcast(&self, room: &Room) {
        for seat in &room.seats {
            if let Some(tx) = self.sockets.get(&seat.id) {
                let snapshot = Self::snapshot_for(room, &seat.id);
                let _ = tx.send(encode_server(&ServerMessage::Snapshot {
                    snapshot: Box::new(snapshot),
                }));
            }
        }
    }

    fn run_bots(room: &mut Room) {
        for step in 0..400 {
            let Some(game) = room.game.as_ref() else {
                return;
            };
            if matches!(game.phase, Phase::GameOver { .. }) {
                return;
            }
            let bot_id = waiting_on(game)
                .into_iter()
                .find(|id| room.seats.iter().any(|seat| seat.id == *id && seat.bot));
            let Some(bot_id) = bot_id else {
                return;
            };
            let Some(command) = choose_bot_command(game, &bot_id, room.rng.next_u64(step)) else {
                return;
            };
            match apply(game, &bot_id, &command, &mut room.rng) {
                Ok(next) => {
                    room.log
                        .push(narrate(&Self::seat_infos(room), &bot_id, &command));
                    room.game = Some(next);
                }
                Err(_) => return,
            }
        }
    }
}

trait NextU64 {
    fn next_u64(&mut self, salt: u64) -> u64;
}

impl NextU64 for SeedRng {
    fn next_u64(&mut self, salt: u64) -> u64 {
        ((crate::engine::GameRng::next_u32(self) as u64) << 32)
            ^ (crate::engine::GameRng::next_u32(self) as u64)
            ^ salt
    }
}

fn random_token() -> String {
    let mut bytes = [0u8; 24];
    rand::thread_rng().fill_bytes(&mut bytes);
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn random_id(prefix: &str) -> String {
    let mut bytes = [0u8; 8];
    rand::thread_rng().fill_bytes(&mut bytes);
    format!(
        "{prefix}_{}",
        bytes
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
    )
}

fn random_code(existing: &HashMap<String, Room>) -> String {
    const LETTERS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ";
    loop {
        let mut code = String::new();
        for _ in 0..4 {
            let index = (rand::thread_rng().next_u32() as usize) % LETTERS.len();
            code.push(LETTERS[index] as char);
        }
        if !existing.contains_key(&code) {
            return code;
        }
    }
}

pub async fn serve(addr: SocketAddr, seed: u64) -> Result<SocketAddr, String> {
    let listener = TcpListener::bind(addr)
        .await
        .map_err(|error| error.to_string())?;
    let bound = listener.local_addr().map_err(|error| error.to_string())?;
    let hub = Arc::new(Mutex::new(Hub::new(seed)));
    tokio::spawn(async move {
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                break;
            };
            let hub = hub.clone();
            tokio::spawn(async move {
                let _ = handle_connection(stream, hub).await;
            });
        }
    });
    Ok(bound)
}

async fn handle_connection(mut stream: TcpStream, hub: Arc<Mutex<Hub>>) -> Result<(), String> {
    let mut buf = vec![0u8; 8192];
    let n = stream
        .peek(&mut buf)
        .await
        .map_err(|error| error.to_string())?;
    let preview = String::from_utf8_lossy(&buf[..n]);
    if preview.to_ascii_lowercase().contains("upgrade: websocket") {
        handle_ws(stream, hub, &preview).await
    } else {
        handle_http(&mut stream, hub).await
    }
}

async fn handle_http(stream: &mut TcpStream, hub: Arc<Mutex<Hub>>) -> Result<(), String> {
    let mut raw = Vec::new();
    let mut buf = [0u8; 1024];
    loop {
        let n = stream
            .read(&mut buf)
            .await
            .map_err(|error| error.to_string())?;
        if n == 0 {
            break;
        }
        raw.extend_from_slice(&buf[..n]);
        if raw.windows(4).any(|window| window == b"\r\n\r\n") {
            break;
        }
        if raw.len() > 16_384 {
            return Err("request too large".into());
        }
    }
    let text = String::from_utf8_lossy(&raw);
    let (head, rest) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    let mut lines = head.lines();
    let request_line = lines.next().unwrap_or("");
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("");
    let content_length = lines
        .find_map(|line| {
            let (name, value) = line.split_once(':')?;
            if name.eq_ignore_ascii_case("content-length") {
                value.trim().parse::<usize>().ok()
            } else {
                None
            }
        })
        .unwrap_or(0);
    let mut body = rest.as_bytes().to_vec();
    while body.len() < content_length {
        let n = stream
            .read(&mut buf)
            .await
            .map_err(|error| error.to_string())?;
        if n == 0 {
            break;
        }
        body.extend_from_slice(&buf[..n]);
    }
    let body = String::from_utf8_lossy(&body[..content_length.min(body.len())]).to_string();

    if method == "GET" && path == "/api/health" {
        return write_http(stream, 200, r#"{"ok":true}"#).await;
    }

    if method == "POST" && path == "/api/rooms" {
        let name = parse_name_body(&body)?;
        let mut hub = hub.lock().await;
        let code = random_code(&hub.rooms);
        let player_id = random_id("pl");
        let token = random_token();
        hub.sessions.insert(
            token.clone(),
            Session {
                token: token.clone(),
                room_code: code.clone(),
                occupant_id: player_id.clone(),
            },
        );
        let seed = hub.seed;
        hub.rooms.insert(
            code.clone(),
            Room {
                code: code.clone(),
                host_id: player_id.clone(),
                seats: vec![Seat {
                    id: player_id.clone(),
                    name,
                    connected: false,
                    bot: false,
                }],
                game: None,
                rng: SeedRng::new(seed),
                started: false,
                log: vec!["Waiting in lobby.".into()],
                processed: HashMap::new(),
            },
        );
        let payload = serde_json::json!({
            "roomCode": code,
            "playerId": player_id,
            "sessionToken": token,
            "joinPath": format!("/r/{code}"),
        });
        return write_http(stream, 201, &payload.to_string()).await;
    }

    if method == "POST" {
        if let Some(code) = path
            .strip_prefix("/api/rooms/")
            .and_then(|rest| rest.strip_suffix("/join"))
        {
            let code = code.to_ascii_uppercase();
            if !valid_room_code(&code) {
                return write_http(stream, 400, r#"{"error":"invalid room code"}"#).await;
            }
            let name = parse_name_body(&body)?;
            let mut hub = hub.lock().await;
            let Some(room) = hub.rooms.get_mut(&code) else {
                return write_http(stream, 404, r#"{"error":"room not found"}"#).await;
            };
            if room.started {
                return write_http(stream, 409, r#"{"error":"game already started"}"#).await;
            }
            if room.seats.len() >= 6 {
                return write_http(stream, 409, r#"{"error":"room is full"}"#).await;
            }
            let player_id = random_id("pl");
            let token = random_token();
            room.seats.push(Seat {
                id: player_id.clone(),
                name: name.clone(),
                connected: false,
                bot: false,
            });
            room.log.push(format!("{name} joined."));
            hub.sessions.insert(
                token.clone(),
                Session {
                    token: token.clone(),
                    room_code: code.clone(),
                    occupant_id: player_id.clone(),
                },
            );
            if let Some(room) = hub.rooms.get(&code) {
                hub.broadcast(room);
            }
            let payload = serde_json::json!({
                "roomCode": code,
                "playerId": player_id,
                "sessionToken": token,
                "joinPath": format!("/r/{code}"),
                "role": "player",
            });
            return write_http(stream, 201, &payload.to_string()).await;
        }
    }

    write_http(stream, 404, r#"{"error":"not found"}"#).await
}

fn parse_name_body(body: &str) -> Result<String, String> {
    let value: serde_json::Value = serde_json::from_str(body).map_err(|error| error.to_string())?;
    let name = value
        .get("name")
        .and_then(|value| value.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if !valid_name(&name) {
        return Err("invalid name".into());
    }
    Ok(name)
}

async fn write_http(stream: &mut TcpStream, status: u16, body: &str) -> Result<(), String> {
    let reason = match status {
        200 => "OK",
        201 => "Created",
        400 => "Bad Request",
        404 => "Not Found",
        409 => "Conflict",
        _ => "Error",
    };
    let response = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream
        .write_all(response.as_bytes())
        .await
        .map_err(|error| error.to_string())
}

async fn handle_ws(stream: TcpStream, hub: Arc<Mutex<Hub>>, preview: &str) -> Result<(), String> {
    let mut stream = stream;
    let mut raw = Vec::new();
    let mut buf = [0u8; 1024];
    loop {
        let n = stream
            .read(&mut buf)
            .await
            .map_err(|error| error.to_string())?;
        if n == 0 {
            return Ok(());
        }
        raw.extend_from_slice(&buf[..n]);
        if raw.windows(4).any(|window| window == b"\r\n\r\n") {
            break;
        }
    }
    let request = String::from_utf8_lossy(&raw);
    let path = request
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .unwrap_or("/");
    if path != "/ws" {
        write_http(&mut stream, 404, r#"{"error":"not found"}"#).await?;
        return Ok(());
    }
    let key = request.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        if name.eq_ignore_ascii_case("sec-websocket-key") {
            Some(value.trim().to_string())
        } else {
            None
        }
    });
    let Some(key) = key else {
        return Err("missing websocket key".into());
    };
    let accept = derive_accept_key(key.as_bytes());
    let response = format!(
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n"
    );
    stream
        .write_all(response.as_bytes())
        .await
        .map_err(|error| error.to_string())?;
    let leftover = raw
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .map(|index| raw[index + 4..].to_vec())
        .unwrap_or_default();
    if !leftover.is_empty() {
        return Err("unexpected websocket payload before handshake finished".into());
    }
    let _ = preview;
    let ws = WebSocketStream::from_raw_socket(stream, Role::Server, None).await;
    drive_socket(ws, hub).await
}

async fn drive_socket(ws: WebSocketStream<TcpStream>, hub: Arc<Mutex<Hub>>) -> Result<(), String> {
    let (mut sink, mut source) = ws.split();
    let (tx, mut rx) = mpsc::unbounded_channel::<String>();
    let writer = tokio::spawn(async move {
        while let Some(frame) = rx.recv().await {
            if sink.send(Message::Text(frame.into())).await.is_err() {
                break;
            }
        }
    });
    let mut occupant: Option<String> = None;
    while let Some(message) = source.next().await {
        let Ok(Message::Text(text)) = message else {
            continue;
        };
        let parsed = match parse_client_message(&text) {
            Ok(message) => message,
            Err(_) => {
                let _ = tx.send(encode_server(&ServerMessage::Error {
                    code: "malformed".into(),
                    message: "Malformed payload".into(),
                }));
                continue;
            }
        };
        match parsed {
            ClientMessage::Hello { session_token } => {
                let mut hub = hub.lock().await;
                let Some(session) = hub.sessions.get(&session_token).cloned_session() else {
                    let _ = tx.send(encode_server(&ServerMessage::Error {
                        code: "unauthorized".into(),
                        message: "Unknown session".into(),
                    }));
                    continue;
                };
                occupant = Some(session.occupant_id.clone());
                hub.sockets.insert(session.occupant_id.clone(), tx.clone());
                if let Some(room) = hub.rooms.get_mut(&session.room_code) {
                    if let Some(seat) = room
                        .seats
                        .iter_mut()
                        .find(|seat| seat.id == session.occupant_id)
                    {
                        seat.connected = true;
                    }
                    let _ = tx.send(encode_server(&ServerMessage::Welcome {
                        player_id: session.occupant_id.clone(),
                        room_code: room.code.clone(),
                        role: SeatRole::Player,
                        join_path: format!("/r/{}", room.code),
                    }));
                }
                if let Some(room) = hub.rooms.get(&session.room_code) {
                    hub.broadcast(room);
                }
            }
            other => {
                let Some(player_id) = occupant.clone() else {
                    let _ = tx.send(encode_server(&ServerMessage::Error {
                        code: "unauthorized".into(),
                        message: "Hello first".into(),
                    }));
                    continue;
                };
                let mut hub = hub.lock().await;
                let room_code = hub
                    .sessions
                    .values()
                    .find(|session| session.occupant_id == player_id)
                    .map(|session| session.room_code.clone());
                let Some(room_code) = room_code else {
                    continue;
                };
                if let Err((code, message)) = apply_client(&mut hub, &room_code, &player_id, other)
                {
                    let _ = tx.send(encode_server(&ServerMessage::Error { code, message }));
                }
                if let Some(room) = hub.rooms.get_mut(&room_code) {
                    Hub::run_bots(room);
                }
                if let Some(room) = hub.rooms.get(&room_code) {
                    hub.broadcast(room);
                }
            }
        }
    }
    if let Some(player_id) = occupant {
        let mut hub = hub.lock().await;
        hub.sockets.remove(&player_id);
        let room_code = hub
            .sessions
            .values()
            .find(|session| session.occupant_id == player_id)
            .map(|session| session.room_code.clone());
        if let Some(room_code) = room_code {
            if let Some(room) = hub.rooms.get_mut(&room_code) {
                if let Some(seat) = room.seats.iter_mut().find(|seat| seat.id == player_id) {
                    seat.connected = false;
                }
            }
            if let Some(room) = hub.rooms.get(&room_code) {
                hub.broadcast(room);
            }
        }
    }
    writer.abort();
    Ok(())
}

trait CloneSession {
    fn cloned_session(&self) -> Option<Session>;
}

impl CloneSession for Option<&Session> {
    fn cloned_session(&self) -> Option<Session> {
        self.map(|session| Session {
            token: session.token.clone(),
            room_code: session.room_code.clone(),
            occupant_id: session.occupant_id.clone(),
        })
    }
}

fn apply_client(
    hub: &mut Hub,
    room_code: &str,
    player_id: &str,
    message: ClientMessage,
) -> Result<(), (String, String)> {
    let room = hub
        .rooms
        .get_mut(room_code)
        .ok_or_else(|| ("not_found".into(), "Room gone".into()))?;
    match message {
        ClientMessage::Hello { .. } => Ok(()),
        ClientMessage::AddBot => {
            if room.host_id != player_id {
                return Err(("forbidden".into(), "Only the host can add a bot".into()));
            }
            if room.started {
                return Err(("wrong_phase".into(), "Cannot add a bot after start".into()));
            }
            if room.seats.len() >= 6 {
                return Err(("illegal_action".into(), "Room is full".into()));
            }
            let bot_count = room.seats.iter().filter(|seat| seat.bot).count() + 1;
            let name = format!("Bot {bot_count}");
            room.seats.push(Seat {
                id: random_id("bot"),
                name: name.clone(),
                connected: true,
                bot: true,
            });
            room.log.push(format!("{name} joined."));
            Ok(())
        }
        ClientMessage::RemoveBot { bot_id } => {
            if room.host_id != player_id {
                return Err(("forbidden".into(), "Only the host can remove a bot".into()));
            }
            room.seats.retain(|seat| !(seat.bot && seat.id == bot_id));
            Ok(())
        }
        ClientMessage::Start => {
            if room.host_id != player_id {
                return Err(("forbidden".into(), "Only the host can start".into()));
            }
            if room.started {
                return Err(("wrong_phase".into(), "Already started".into()));
            }
            if room.seats.len() < 2 {
                return Err(("illegal_action".into(), "Need at least 2 players".into()));
            }
            let ids: Vec<String> = room.seats.iter().map(|seat| seat.id.clone()).collect();
            let game = create_game(&ids, &mut room.rng)
                .map_err(|error| (error.code.to_string(), error.message))?;
            room.game = Some(game);
            room.started = true;
            room.log.push("The coup begins.".into());
            Ok(())
        }
        ClientMessage::Rematch => {
            if room.host_id != player_id {
                return Err(("forbidden".into(), "Only the host can rematch".into()));
            }
            let finished = room
                .game
                .as_ref()
                .map(|game| matches!(game.phase, Phase::GameOver { .. }))
                .unwrap_or(false);
            if !finished {
                return Err((
                    "wrong_phase".into(),
                    "Rematch only after a finished game".into(),
                ));
            }
            let ids: Vec<String> = room.seats.iter().map(|seat| seat.id.clone()).collect();
            let game = create_game(&ids, &mut room.rng)
                .map_err(|error| (error.code.to_string(), error.message))?;
            room.game = Some(game);
            room.log.push("Rematch.".into());
            Ok(())
        }
        ClientMessage::Command {
            command_id,
            command,
        } => {
            if !room.started {
                return Err(("wrong_phase".into(), "Game has not started".into()));
            }
            let key = format!("{player_id}:{command_id}");
            if let Some(prior) = room.processed.get(&key) {
                return prior.clone();
            }
            let Some(game) = room.game.as_ref() else {
                return Err(("wrong_phase".into(), "Game has not started".into()));
            };
            let result = apply(game, player_id, &command, &mut room.rng);
            match result {
                Ok(next) => {
                    room.log
                        .push(narrate(&Hub::seat_infos(room), player_id, &command));
                    room.game = Some(next);
                    room.processed.insert(key, Ok(()));
                    Ok(())
                }
                Err(error) => {
                    let err = (error.code.to_string(), error.message);
                    room.processed.insert(key, Err(err.clone()));
                    Err(err)
                }
            }
        }
    }
}
