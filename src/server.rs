use crate::bot;
use crate::engine::{apply, legal_commands, project, Command, Game, Phase, Viewer};
use crate::protocol::{ClientMsg, LobbyView, SeatView, ServerMsg};
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::response::{Html, IntoResponse};
use axum::routing::get;
use axum::Router;
use futures_util::{SinkExt, StreamExt};
use rand::Rng;
use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::sync::{mpsc, oneshot, Mutex};
use uuid::Uuid;

const INDEX: &str = include_str!("../web/index.html");
const CSS: &str = include_str!("../web/app.css");
const JS: &str = include_str!("../web/app.js");
const BOT_NAMES: [&str; 5] = ["Clerk", "Envoy", "Warden", "Scribe", "Herald"];

#[derive(Clone)]
struct App {
    rooms: Arc<Mutex<HashMap<String, mpsc::UnboundedSender<RoomMsg>>>>,
    tokens: Arc<Mutex<HashMap<String, String>>>,
}

enum RoomMsg {
    Sit {
        name: String,
        token: String,
        tx: mpsc::UnboundedSender<ServerMsg>,
        reply: oneshot::Sender<Result<usize, String>>,
    },
    Reattach {
        token: String,
        tx: mpsc::UnboundedSender<ServerMsg>,
        reply: oneshot::Sender<Result<usize, String>>,
    },
    Detach {
        token: String,
    },
    Start {
        token: String,
    },
    AddBot {
        token: String,
    },
    Rematch {
        token: String,
    },
    Play {
        token: String,
        command_id: String,
        command: Command,
    },
    BotTick {
        gen: u64,
    },
    Timeout {
        gen: u64,
    },
}

struct Seat {
    name: String,
    token: String,
    bot: bool,
    connected: bool,
    tx: Option<mpsc::UnboundedSender<ServerMsg>>,
}

struct Room {
    code: String,
    seats: Vec<Seat>,
    host: Option<usize>,
    game: Option<Game>,
    last_winner: Option<usize>,
    seen: HashSet<String>,
    tick: u64,
    out: mpsc::UnboundedSender<RoomMsg>,
}

pub fn app() -> Router {
    let state = App {
        rooms: Arc::new(Mutex::new(HashMap::new())),
        tokens: Arc::new(Mutex::new(HashMap::new())),
    };
    Router::new()
        .route("/", get(index))
        .route("/r/:code", get(index))
        .route("/app.css", get(css))
        .route("/app.js", get(js))
        .route("/favicon.svg", get(favicon))
        .route("/health", get(|| async { "ok" }))
        .route("/ws", get(ws_upgrade))
        .with_state(state)
}

pub async fn run(addr: SocketAddr) {
    let listener = TcpListener::bind(addr).await.expect("bind");
    axum::serve(listener, app()).await.expect("serve");
}

pub async fn spawn() -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        axum::serve(listener, app()).await.expect("serve");
    });
    addr
}

async fn index() -> Html<&'static str> {
    Html(INDEX)
}

async fn css() -> impl IntoResponse {
    ([("content-type", "text/css; charset=utf-8")], CSS)
}

async fn js() -> impl IntoResponse {
    (
        [("content-type", "application/javascript; charset=utf-8")],
        JS,
    )
}

async fn favicon() -> impl IntoResponse {
    (
        [("content-type", "image/svg+xml")],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><rect width="32" height="32" fill="#1b130e"/><path fill="#b08948" d="M6 20h20v4H6zM8 20 12 8l4 7 4-7 4 12z"/></svg>"##,
    )
}

async fn ws_upgrade(ws: WebSocketUpgrade, State(app): State<App>) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_socket(socket, app))
}

async fn handle_socket(socket: WebSocket, app: App) {
    let (mut sink, mut stream) = socket.split();
    let (tx, mut rx) = mpsc::unbounded_channel::<ServerMsg>();
    let writer = tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            let Ok(text) = serde_json::to_string(&msg) else {
                continue;
            };
            if sink.send(Message::Text(text)).await.is_err() {
                break;
            }
        }
    });

    let mut token: Option<String> = None;
    let mut room_tx: Option<mpsc::UnboundedSender<RoomMsg>> = None;

    while let Some(Ok(frame)) = stream.next().await {
        let Message::Text(text) = frame else {
            continue;
        };
        let Ok(msg) = serde_json::from_str::<ClientMsg>(&text) else {
            tracing::warn!(%text, "rejected client message");
            let _ = tx.send(ServerMsg::Error {
                message: "The court rejected that message.".into(),
            });
            continue;
        };
        match msg {
            ClientMsg::Create { name } => {
                if token.is_some() {
                    continue;
                }
                match create_and_sit(&app, name, tx.clone()).await {
                    Ok((new_token, sender)) => {
                        token = Some(new_token);
                        room_tx = Some(sender);
                    }
                    Err(message) => {
                        let _ = tx.send(ServerMsg::Error { message });
                    }
                }
            }
            ClientMsg::Join { code, name } => {
                if token.is_some() {
                    continue;
                }
                match join_and_sit(&app, &code, name, tx.clone()).await {
                    Ok((new_token, sender)) => {
                        token = Some(new_token);
                        room_tx = Some(sender);
                    }
                    Err(message) => {
                        let _ = tx.send(ServerMsg::Error { message });
                    }
                }
            }
            ClientMsg::Reconnect { token: saved } => {
                if token.is_some() {
                    continue;
                }
                match reconnect(&app, &saved, tx.clone()).await {
                    Ok(sender) => {
                        token = Some(saved);
                        room_tx = Some(sender);
                    }
                    Err(message) => {
                        let _ = tx.send(ServerMsg::Error { message });
                    }
                }
            }
            ClientMsg::Start => send_room(&room_tx, &token, |token| RoomMsg::Start { token }),
            ClientMsg::AddBot => send_room(&room_tx, &token, |token| RoomMsg::AddBot { token }),
            ClientMsg::Rematch => send_room(&room_tx, &token, |token| RoomMsg::Rematch { token }),
            ClientMsg::Play {
                command_id,
                command,
            } => {
                if let (Some(token), Some(room)) = (&token, &room_tx) {
                    let _ = room.send(RoomMsg::Play {
                        token: token.clone(),
                        command_id,
                        command,
                    });
                }
            }
        }
    }

    if let (Some(token), Some(room)) = (token, room_tx) {
        let _ = room.send(RoomMsg::Detach { token });
    }
    writer.abort();
}

fn send_room(
    room_tx: &Option<mpsc::UnboundedSender<RoomMsg>>,
    token: &Option<String>,
    make: impl FnOnce(String) -> RoomMsg,
) {
    if let (Some(token), Some(room)) = (token, room_tx) {
        let _ = room.send(make(token.clone()));
    }
}

async fn create_and_sit(
    app: &App,
    name: String,
    tx: mpsc::UnboundedSender<ServerMsg>,
) -> Result<(String, mpsc::UnboundedSender<RoomMsg>), String> {
    let name = clean_name(&name)?;
    let mut rooms = app.rooms.lock().await;
    let code = fresh_code(&rooms);
    let (room_tx, room_rx) = mpsc::unbounded_channel();
    rooms.insert(code.clone(), room_tx.clone());
    drop(rooms);
    tokio::spawn(room_loop(code.clone(), room_tx.clone(), room_rx));
    sit(app, &code, name, tx, room_tx).await
}

async fn join_and_sit(
    app: &App,
    code: &str,
    name: String,
    tx: mpsc::UnboundedSender<ServerMsg>,
) -> Result<(String, mpsc::UnboundedSender<RoomMsg>), String> {
    let name = clean_name(&name)?;
    let code = code.trim().to_ascii_uppercase();
    let rooms = app.rooms.lock().await;
    let room_tx = rooms
        .get(&code)
        .cloned()
        .ok_or_else(|| "No table uses that code.".to_string())?;
    drop(rooms);
    sit(app, &code, name, tx, room_tx).await
}

async fn sit(
    app: &App,
    code: &str,
    name: String,
    tx: mpsc::UnboundedSender<ServerMsg>,
    room_tx: mpsc::UnboundedSender<RoomMsg>,
) -> Result<(String, mpsc::UnboundedSender<RoomMsg>), String> {
    let token = Uuid::new_v4().to_string();
    let (reply, wait) = oneshot::channel();
    room_tx
        .send(RoomMsg::Sit {
            name,
            token: token.clone(),
            tx,
            reply,
        })
        .map_err(|_| "That table has closed.".to_string())?;
    wait.await
        .map_err(|_| "That table has closed.".to_string())??;
    app.tokens
        .lock()
        .await
        .insert(token.clone(), code.to_string());
    Ok((token, room_tx))
}

async fn reconnect(
    app: &App,
    token: &str,
    tx: mpsc::UnboundedSender<ServerMsg>,
) -> Result<mpsc::UnboundedSender<RoomMsg>, String> {
    let code = app
        .tokens
        .lock()
        .await
        .get(token)
        .cloned()
        .ok_or_else(|| "That seat token is unknown.".to_string())?;
    let room_tx = app
        .rooms
        .lock()
        .await
        .get(&code)
        .cloned()
        .ok_or_else(|| "That table has closed.".to_string())?;
    let (reply, wait) = oneshot::channel();
    room_tx
        .send(RoomMsg::Reattach {
            token: token.to_string(),
            tx,
            reply,
        })
        .map_err(|_| "That table has closed.".to_string())?;
    wait.await
        .map_err(|_| "That table has closed.".to_string())??;
    Ok(room_tx)
}

fn clean_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 20 {
        Err("Use a name of 1 to 20 characters.".into())
    } else {
        Ok(name.to_string())
    }
}

fn fresh_code(rooms: &HashMap<String, mpsc::UnboundedSender<RoomMsg>>) -> String {
    let mut rng = rand::thread_rng();
    loop {
        let code: String = (0..4)
            .map(|_| (b'A' + rng.gen_range(0..26)) as char)
            .collect();
        if !rooms.contains_key(&code) {
            return code;
        }
    }
}

async fn room_loop(
    code: String,
    out: mpsc::UnboundedSender<RoomMsg>,
    mut rx: mpsc::UnboundedReceiver<RoomMsg>,
) {
    let mut room = Room {
        code,
        seats: Vec::new(),
        host: None,
        game: None,
        last_winner: None,
        seen: HashSet::new(),
        tick: 0,
        out,
    };
    while let Some(msg) = rx.recv().await {
        match msg {
            RoomMsg::Sit {
                name,
                token,
                tx,
                reply,
            } => {
                let result = room.sit(name, token, tx);
                let _ = reply.send(result);
            }
            RoomMsg::Reattach { token, tx, reply } => {
                let result = room.reattach(token, tx);
                let _ = reply.send(result);
            }
            RoomMsg::Detach { token } => room.detach(&token),
            RoomMsg::Start { token } => room.start(&token),
            RoomMsg::AddBot { token } => room.add_bot(&token),
            RoomMsg::Rematch { token } => room.rematch(&token),
            RoomMsg::Play {
                token,
                command_id,
                command,
            } => room.play(&token, command_id, command),
            RoomMsg::BotTick { gen } => room.bot_tick(gen),
            RoomMsg::Timeout { gen } => room.timeout(gen),
        }
        room.broadcast();
        room.schedule();
    }
}

impl Room {
    fn sit(
        &mut self,
        name: String,
        token: String,
        tx: mpsc::UnboundedSender<ServerMsg>,
    ) -> Result<usize, String> {
        if self.game.is_some() {
            return Err("That game has already begun.".into());
        }
        if self.seats.len() >= 6 {
            return Err("The table is full.".into());
        }
        let seat = self.seats.len();
        self.seats.push(Seat {
            name,
            token: token.clone(),
            bot: false,
            connected: true,
            tx: Some(tx.clone()),
        });
        if self.host.is_none() {
            self.host = Some(seat);
        }
        let _ = tx.send(ServerMsg::Welcome {
            token,
            code: self.code.clone(),
            seat: Some(seat),
            host: self.host == Some(seat),
        });
        Ok(seat)
    }

    fn reattach(
        &mut self,
        token: String,
        tx: mpsc::UnboundedSender<ServerMsg>,
    ) -> Result<usize, String> {
        let seat = self
            .seats
            .iter()
            .position(|s| s.token == token)
            .ok_or_else(|| "That seat token is unknown.".to_string())?;
        self.seats[seat].connected = true;
        self.seats[seat].tx = Some(tx.clone());
        let _ = tx.send(ServerMsg::Welcome {
            token,
            code: self.code.clone(),
            seat: Some(seat),
            host: self.host == Some(seat),
        });
        Ok(seat)
    }

    fn detach(&mut self, token: &str) {
        if let Some(seat) = self.seats.iter_mut().find(|s| s.token == token) {
            seat.connected = false;
            seat.tx = None;
        }
        self.transfer_host();
    }

    fn transfer_host(&mut self) {
        if let Some(host) = self.host {
            if self.seats.get(host).is_some_and(|s| s.connected && !s.bot) {
                return;
            }
        }
        self.host = self
            .seats
            .iter()
            .position(|s| s.connected && !s.bot)
            .or_else(|| self.seats.iter().position(|s| !s.bot));
    }

    fn host_ok(&self, token: &str) -> bool {
        self.seat_of(token) == self.host
    }

    fn seat_of(&self, token: &str) -> Option<usize> {
        self.seats.iter().position(|s| s.token == token)
    }

    fn start(&mut self, token: &str) {
        if !self.host_ok(token) || self.game.is_some() {
            self.tell(token, "Only the host can open a waiting table.");
            return;
        }
        if self.seats.len() < 2 {
            self.tell(token, "Two players are required.");
            return;
        }
        self.deal();
    }

    fn rematch(&mut self, token: &str) {
        if !self.host_ok(token) {
            self.tell(token, "Only the host can call a rematch.");
            return;
        }
        if !matches!(
            self.game.as_ref().map(|g| &g.phase),
            Some(Phase::GameOver { .. })
        ) {
            self.tell(token, "The current game is still live.");
            return;
        }
        self.deal();
    }

    fn deal(&mut self) {
        let names = self.seats.iter().map(|s| s.name.clone()).collect();
        let seed = rand::thread_rng().gen();
        let mut game = Game::new(names, seed);
        if let Some(winner) = self.last_winner {
            if winner < game.players.len() {
                game.phase = Phase::AwaitingAction { actor: winner };
            }
        }
        self.seen.clear();
        self.game = Some(game);
    }

    fn add_bot(&mut self, token: &str) {
        if !self.host_ok(token) || self.game.is_some() {
            self.tell(token, "Only the host can seat a bot before the deal.");
            return;
        }
        if self.seats.len() >= 6 {
            self.tell(token, "The table is full.");
            return;
        }
        let name = BOT_NAMES[self.seats.iter().filter(|s| s.bot).count() % BOT_NAMES.len()];
        self.seats.push(Seat {
            name: name.to_string(),
            token: format!("bot-{}", Uuid::new_v4()),
            bot: true,
            connected: true,
            tx: None,
        });
    }

    fn play(&mut self, token: &str, command_id: String, command: Command) {
        let Some(seat) = self.seat_of(token) else {
            return;
        };
        if !self.seen.insert(format!("{seat}:{command_id}")) {
            return;
        }
        let Some(game) = self.game.clone() else {
            self.tell(token, "The deal has not started.");
            return;
        };
        match apply(game, seat, command) {
            Ok(next) => {
                if let Phase::GameOver { winner } = next.phase {
                    self.last_winner = Some(winner);
                }
                self.game = Some(next);
            }
            Err(_) => self.tell(token, "That move is not legal now."),
        }
    }

    fn bot_tick(&mut self, gen: u64) {
        if gen != self.tick {
            return;
        }
        let Some(game) = self.game.clone() else {
            return;
        };
        for seat in 0..self.seats.len() {
            if !self.seats[seat].bot {
                continue;
            }
            if legal_commands(&game, seat).is_empty() {
                continue;
            }
            if let Some(command) = bot::choose(&game, seat, game.seed ^ self.tick) {
                if let Ok(next) = apply(game, seat, command) {
                    if let Phase::GameOver { winner } = next.phase {
                        self.last_winner = Some(winner);
                    }
                    self.game = Some(next);
                }
                return;
            }
        }
    }

    fn timeout(&mut self, gen: u64) {
        if gen != self.tick {
            return;
        }
        let Some(game) = self.game.clone() else {
            return;
        };
        for seat in 0..self.seats.len() {
            if self.seats[seat].bot || self.seats[seat].connected {
                continue;
            }
            let legal = legal_commands(&game, seat);
            if legal.is_empty() {
                continue;
            }
            let command = if legal.contains(&Command::Pass) {
                Command::Pass
            } else if legal.contains(&Command::Concede) {
                Command::Concede
            } else {
                legal[0].clone()
            };
            if let Ok(next) = apply(game, seat, command) {
                self.game = Some(next);
            }
            return;
        }
        if let Some(game) = self.game.clone() {
            for seat in 0..self.seats.len() {
                if self.seats[seat].bot {
                    continue;
                }
                if legal_commands(&game, seat).contains(&Command::Pass) {
                    if let Ok(next) = apply(game, seat, Command::Pass) {
                        self.game = Some(next);
                    }
                    return;
                }
            }
        }
    }

    fn schedule(&mut self) {
        self.tick += 1;
        let gen = self.tick;
        let Some(game) = &self.game else {
            return;
        };
        if matches!(game.phase, Phase::GameOver { .. }) {
            return;
        }
        let bot_ready = self.seats.iter().enumerate().any(|(i, s)| {
            s.bot
                && self
                    .game
                    .as_ref()
                    .is_some_and(|g| !legal_commands(g, i).is_empty())
        });
        if bot_ready {
            let out = self.out.clone();
            tokio::spawn(async move {
                tokio::time::sleep(bot_delay()).await;
                let _ = out.send(RoomMsg::BotTick { gen });
            });
            return;
        }
        let human_pending = self.seats.iter().enumerate().any(|(i, s)| {
            !s.bot
                && self
                    .game
                    .as_ref()
                    .is_some_and(|g| !legal_commands(g, i).is_empty())
        });
        if human_pending {
            let out = self.out.clone();
            tokio::spawn(async move {
                tokio::time::sleep(timeout_delay()).await;
                let _ = out.send(RoomMsg::Timeout { gen });
            });
        }
    }

    fn broadcast(&self) {
        let lobby = self.lobby();
        for (i, seat) in self.seats.iter().enumerate() {
            let Some(tx) = &seat.tx else {
                continue;
            };
            if let Some(game) = &self.game {
                let view = Box::new(project(game, Viewer::Player(i)));
                let _ = tx.send(ServerMsg::State {
                    view,
                    lobby: lobby.clone(),
                });
            } else {
                let _ = tx.send(ServerMsg::Lobby {
                    lobby: lobby.clone(),
                });
            }
        }
    }

    fn lobby(&self) -> LobbyView {
        LobbyView {
            code: self.code.clone(),
            host_seat: self.host,
            started: self.game.is_some(),
            seats: self
                .seats
                .iter()
                .map(|s| SeatView {
                    name: s.name.clone(),
                    bot: s.bot,
                    connected: s.connected || s.bot,
                })
                .collect(),
            invite_path: format!("/r/{}", self.code),
        }
    }

    fn tell(&self, token: &str, message: &str) {
        if let Some(seat) = self.seats.iter().find(|s| s.token == token) {
            if let Some(tx) = &seat.tx {
                let _ = tx.send(ServerMsg::Error {
                    message: message.into(),
                });
            }
        }
    }
}

fn bot_delay() -> Duration {
    Duration::from_millis(env_ms("COUP_BOT_MS", 650))
}

fn timeout_delay() -> Duration {
    Duration::from_millis(env_ms("COUP_TIMEOUT_MS", 45_000))
}

fn env_ms(key: &str, default: u64) -> u64 {
    std::env::var(key)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}
