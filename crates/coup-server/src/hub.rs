use crate::metrics::Metrics;
use crate::protocol::{valid_name, valid_room_code, valid_session_token, ClientMessage};
use crate::room::{run_room, Role, Room, RoomConfig, RoomMsg, Seat, Spectator};
use axum::body::Body;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::{Path as FsPath, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::sync::{mpsc, oneshot, RwLock};
use tower_http::services::ServeDir;

#[derive(Clone)]
pub struct ServerOptions {
    pub host: String,
    pub port: u16,
    pub seed: Option<u32>,
    pub response_timeout_ms: u64,
    pub bot_delay_ms: u64,
    pub public_dir: PathBuf,
    pub drain_timeout_ms: u64,
}

impl Default for ServerOptions {
    fn default() -> Self {
        Self {
            host: std::env::var("HOST").unwrap_or_else(|_| "0.0.0.0".into()),
            port: std::env::var("PORT")
                .ok()
                .and_then(|value| value.parse().ok())
                .unwrap_or(3456),
            seed: std::env::var("COUP_SEED").ok().and_then(|value| value.parse().ok()),
            response_timeout_ms: std::env::var("RESPONSE_TIMEOUT_MS")
                .ok()
                .and_then(|value| value.parse().ok())
                .unwrap_or(90_000),
            bot_delay_ms: std::env::var("BOT_DELAY_MS")
                .ok()
                .and_then(|value| value.parse().ok())
                .unwrap_or(850),
            public_dir: std::env::var("PUBLIC_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|_| PathBuf::from("public")),
            drain_timeout_ms: std::env::var("COUP_DRAIN_TIMEOUT_MS")
                .ok()
                .and_then(|value| value.parse().ok())
                .unwrap_or(15_000),
        }
    }
}

#[derive(Clone)]
struct Session {
    room_code: String,
    occupant_id: String,
    role: Role,
}

struct RoomHandle {
    tx: mpsc::Sender<RoomMsg>,
}

#[derive(Clone)]
struct Hub {
    rooms: Arc<RwLock<HashMap<String, Arc<RoomHandle>>>>,
    sessions: Arc<RwLock<HashMap<String, Session>>>,
    metrics: Arc<Metrics>,
    draining: Arc<AtomicBool>,
    conn_seq: Arc<AtomicU64>,
    options: ServerOptions,
}

#[derive(Deserialize)]
struct NameBody {
    name: String,
}

pub struct RunningServer {
    pub port: u16,
    shutdown: Option<oneshot::Sender<()>>,
    join: Option<tokio::task::JoinHandle<()>>,
}

impl RunningServer {
    pub async fn close(mut self) {
        if let Some(tx) = self.shutdown.take() {
            let _ = tx.send(());
        }
        if let Some(join) = self.join.take() {
            let _ = join.await;
        }
    }
}

pub async fn start_server(options: ServerOptions) -> Result<RunningServer, String> {
    let hub = Hub {
        rooms: Arc::new(RwLock::new(HashMap::new())),
        sessions: Arc::new(RwLock::new(HashMap::new())),
        metrics: Arc::new(Metrics::default()),
        draining: Arc::new(AtomicBool::new(false)),
        conn_seq: Arc::new(AtomicU64::new(1)),
        options: options.clone(),
    };
    let public = options.public_dir.clone();
    let app = Router::new()
        .route("/healthz", get(healthz))
        .route("/readyz", get(readyz))
        .route("/metrics", get(metrics))
        .route("/api/health", get(healthz))
        .route("/favicon.ico", get(favicon))
        .route("/api/rooms", post(create_room))
        .route("/api/quick", post(create_quick_room))
        .route("/api/rooms/:code/join", post(join_room))
        .route("/api/rooms/:code/spectate", post(spectate_room))
        .route("/ws", get(ws_upgrade))
        .route("/r/:code", get(spa_index))
        .fallback_service(ServeDir::new(public).append_index_html_on_directories(true))
        .with_state(hub.clone());

    let addr: SocketAddr = format!("{}:{}", options.host, options.port)
        .parse()
        .map_err(|err| format!("bad bind address: {err}"))?;
    let listener = TcpListener::bind(addr)
        .await
        .map_err(|err| format!("bind failed: {err}"))?;
    let port = listener.local_addr().map_err(|err| err.to_string())?.port();
    let (shutdown_tx, shutdown_rx) = oneshot::channel();
    let draining = hub.draining.clone();
    let drain_timeout = options.drain_timeout_ms;
    let join = tokio::spawn(async move {
        let server = axum::serve(listener, app).with_graceful_shutdown(async move {
            let _ = shutdown_rx.await;
            draining.store(true, Ordering::SeqCst);
            tokio::time::sleep(std::time::Duration::from_millis(drain_timeout.min(250))).await;
        });
        let _ = server.await;
    });
    Ok(RunningServer {
        port,
        shutdown: Some(shutdown_tx),
        join: Some(join),
    })
}

async fn healthz() -> impl IntoResponse {
    Json(json!({"ok": true}))
}

async fn favicon() -> impl IntoResponse {
    StatusCode::NO_CONTENT
}

async fn readyz(State(hub): State<Hub>) -> impl IntoResponse {
    if hub.draining.load(Ordering::SeqCst) {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({"ok": false, "draining": true})),
        )
    } else {
        (StatusCode::OK, Json(json!({"ok": true, "draining": false})))
    }
}

async fn metrics(State(hub): State<Hub>) -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/plain; version=0.0.4")],
        hub.metrics
            .render(hub.draining.load(Ordering::SeqCst)),
    )
}

async fn spa_index(State(hub): State<Hub>) -> Response {
    serve_file(&hub.options.public_dir.join("index.html"), "text/html; charset=utf-8").await
}

async fn serve_file(path: &FsPath, content_type: &str) -> Response {
    match tokio::fs::read(path).await {
        Ok(bytes) => Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, content_type)
            .body(Body::from(bytes))
            .unwrap(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

fn json_error(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({"error": message}))).into_response()
}

async fn create_room(State(hub): State<Hub>, Json(body): Json<NameBody>) -> Response {
    if hub.draining.load(Ordering::SeqCst) {
        return json_error(StatusCode::SERVICE_UNAVAILABLE, "server draining");
    }
    if !valid_name(&body.name) {
        return json_error(StatusCode::BAD_REQUEST, "invalid name");
    }
    let name = body.name.trim().to_string();
    let code = new_room_code(&hub).await;
    let player_id = new_id("pl");
    let token = new_token();
    let host = Seat {
        id: player_id.clone(),
        name,
        token: token.clone(),
        connected: false,
        bot: false,
        difficulty: None,
    };
    let room = Room::new(code.clone(), host);
    spawn_room(&hub, room).await;
    hub.sessions.write().await.insert(
        token.clone(),
        Session {
            room_code: code.clone(),
            occupant_id: player_id.clone(),
            role: Role::Player,
        },
    );
    hub.metrics.rooms.fetch_add(1, Ordering::Relaxed);
    (
        StatusCode::CREATED,
        Json(json!({
            "roomCode": code,
            "playerId": player_id,
            "sessionToken": token,
            "joinPath": format!("/?room={code}"),
        })),
    )
        .into_response()
}

async fn create_quick_room(State(hub): State<Hub>, Json(body): Json<NameBody>) -> Response {
    if hub.draining.load(Ordering::SeqCst) {
        return json_error(StatusCode::SERVICE_UNAVAILABLE, "server draining");
    }
    if !valid_name(&body.name) {
        return json_error(StatusCode::BAD_REQUEST, "invalid name");
    }
    let name = body.name.trim().to_string();
    let code = new_room_code(&hub).await;
    let player_id = new_id("pl");
    let token = new_token();
    let host = Seat {
        id: player_id.clone(),
        name,
        token: token.clone(),
        connected: false,
        bot: false,
        difficulty: None,
    };
    let room = Room::new(code.clone(), host);
    spawn_room(&hub, room).await;
    hub.sessions.write().await.insert(
        token.clone(),
        Session {
            room_code: code.clone(),
            occupant_id: player_id.clone(),
            role: Role::Player,
        },
    );
    hub.metrics.rooms.fetch_add(1, Ordering::Relaxed);
    let Some(handle) = hub.rooms.read().await.get(&code).cloned() else {
        return json_error(StatusCode::INTERNAL_SERVER_ERROR, "quick room missing");
    };
    let (reply_tx, reply_rx) = oneshot::channel();
    if handle
        .tx
        .send(RoomMsg::QuickStart {
            occupant_id: player_id.clone(),
            reply: reply_tx,
        })
        .await
        .is_err()
    {
        return json_error(StatusCode::NOT_FOUND, "room gone");
    }
    match reply_rx.await {
        Ok(Ok(())) => {}
        Ok(Err(message)) => return json_error(StatusCode::CONFLICT, &message),
        Err(_) => return json_error(StatusCode::NOT_FOUND, "room gone"),
    }
    (
        StatusCode::CREATED,
        Json(json!({
            "roomCode": code,
            "playerId": player_id,
            "sessionToken": token,
            "joinPath": format!("/?room={code}"),
        })),
    )
        .into_response()
}

async fn join_room(State(hub): State<Hub>, Path(code): Path<String>, Json(body): Json<NameBody>) -> Response {
    join_or_spectate(hub, code, body, Role::Player).await
}

async fn spectate_room(
    State(hub): State<Hub>,
    Path(code): Path<String>,
    Json(body): Json<NameBody>,
) -> Response {
    join_or_spectate(hub, code, body, Role::Spectator).await
}

async fn join_or_spectate(hub: Hub, code: String, body: NameBody, role: Role) -> Response {
    if !valid_room_code(&code) {
        return json_error(StatusCode::BAD_REQUEST, "invalid room code");
    }
    if !valid_name(&body.name) {
        return json_error(StatusCode::BAD_REQUEST, "invalid name");
    }
    let code = code.to_ascii_uppercase();
    let Some(handle) = hub.rooms.read().await.get(&code).cloned() else {
        return json_error(StatusCode::NOT_FOUND, "room not found");
    };
    let name = body.name.trim().to_string();
    let token = new_token();
    if role == Role::Player {
        let player_id = new_id("pl");
        let (reply_tx, reply_rx) = oneshot::channel();
        let seat = Seat {
            id: player_id.clone(),
            name,
            token: token.clone(),
            connected: false,
            bot: false,
            difficulty: None,
        };
        if handle
            .tx
            .send(RoomMsg::JoinPlayer {
                seat,
                reply: reply_tx,
            })
            .await
            .is_err()
        {
            return json_error(StatusCode::NOT_FOUND, "room gone");
        }
        match reply_rx.await {
            Ok(Ok(())) => {}
            Ok(Err((status, message))) => {
                return json_error(
                    StatusCode::from_u16(status).unwrap_or(StatusCode::CONFLICT),
                    &message,
                );
            }
            Err(_) => return json_error(StatusCode::NOT_FOUND, "room gone"),
        }
        hub.sessions.write().await.insert(
            token.clone(),
            Session {
                room_code: code.clone(),
                occupant_id: player_id.clone(),
                role,
            },
        );
        (
            StatusCode::CREATED,
            Json(json!({
                "roomCode": code,
                "playerId": player_id,
                "sessionToken": token,
                "joinPath": format!("/?room={code}"),
                "role": "player",
            })),
        )
            .into_response()
    } else {
        let spectator_id = new_id("sp");
        let (reply_tx, reply_rx) = oneshot::channel();
        let spectator = Spectator {
            id: spectator_id.clone(),
            name,
            token: token.clone(),
            connected: false,
        };
        if handle
            .tx
            .send(RoomMsg::JoinSpectator {
                spectator,
                reply: reply_tx,
            })
            .await
            .is_err()
        {
            return json_error(StatusCode::NOT_FOUND, "room gone");
        }
        let _ = reply_rx.await;
        hub.sessions.write().await.insert(
            token.clone(),
            Session {
                room_code: code.clone(),
                occupant_id: spectator_id.clone(),
                role,
            },
        );
        (
            StatusCode::CREATED,
            Json(json!({
                "roomCode": code,
                "playerId": spectator_id,
                "sessionToken": token,
                "joinPath": format!("/?room={code}"),
                "role": "spectator",
            })),
        )
            .into_response()
    }
}

async fn ws_upgrade(ws: WebSocketUpgrade, State(hub): State<Hub>) -> Response {
    ws.on_upgrade(move |socket| handle_socket(socket, hub))
}

async fn handle_socket(socket: WebSocket, hub: Hub) {
    hub.metrics.connections.fetch_add(1, Ordering::Relaxed);
    let (mut sink, mut stream) = socket.split();
    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<String>();
    let writer = tokio::spawn(async move {
        while let Some(frame) = out_rx.recv().await {
            if sink.send(Message::Text(frame)).await.is_err() {
                break;
            }
        }
    });
    let conn_id = hub.conn_seq.fetch_add(1, Ordering::Relaxed);
    let mut bound: Option<Session> = None;
    while let Some(Ok(message)) = stream.next().await {
        let raw = match message {
            Message::Text(text) => text,
            Message::Binary(bytes) => String::from_utf8_lossy(&bytes).to_string(),
            Message::Close(_) => break,
            _ => continue,
        };
        hub.metrics.ws_messages.fetch_add(1, Ordering::Relaxed);
        let parsed: Result<ClientMessage, _> = serde_json::from_str(&raw);
        let Ok(message) = parsed else {
            let _ = out_tx.send(json!({"type":"error","code":"malformed","message":"Malformed JSON"}).to_string());
            continue;
        };
        if let ClientMessage::Hello { session_token } = &message {
            if !valid_session_token(session_token) {
                let _ = out_tx.send(json!({"type":"error","code":"unauthorized","message":"Unknown session"}).to_string());
                continue;
            }
            let session = hub.sessions.read().await.get(session_token).cloned();
            let Some(session) = session else {
                let _ = out_tx.send(json!({"type":"error","code":"unauthorized","message":"Unknown session"}).to_string());
                continue;
            };
            let Some(handle) = hub.rooms.read().await.get(&session.room_code).cloned() else {
                let _ = out_tx.send(json!({"type":"error","code":"not_found","message":"Room gone"}).to_string());
                continue;
            };
            let (reply_tx, reply_rx) = oneshot::channel();
            let _ = handle
                .tx
                .send(RoomMsg::Attach {
                    occupant_id: session.occupant_id.clone(),
                    role: session.role,
                    conn_id,
                    tx: out_tx.clone(),
                    reply: reply_tx,
                })
                .await;
            let _ = reply_rx.await;
            bound = Some(session);
            continue;
        }
        let Some(session) = bound.clone() else {
            let _ = out_tx.send(json!({"type":"error","code":"unauthorized","message":"Hello first"}).to_string());
            continue;
        };
        let Some(handle) = hub.rooms.read().await.get(&session.room_code).cloned() else {
            let _ = out_tx.send(json!({"type":"error","code":"not_found","message":"Room gone"}).to_string());
            continue;
        };
        let _ = handle
            .tx
            .send(RoomMsg::Client {
                occupant_id: session.occupant_id.clone(),
                role: session.role,
                message,
                tx: out_tx.clone(),
            })
            .await;
    }
    if let Some(session) = bound {
        if let Some(handle) = hub.rooms.read().await.get(&session.room_code).cloned() {
            let _ = handle
                .tx
                .send(RoomMsg::Detach {
                    occupant_id: session.occupant_id,
                    conn_id,
                })
                .await;
        }
    }
    writer.abort();
    hub.metrics.connections.fetch_sub(1, Ordering::Relaxed);
}

async fn spawn_room(hub: &Hub, room: Room) {
    let (tx, rx) = mpsc::channel(64);
    let code = room.code.clone();
    let config = RoomConfig {
        seed: hub.options.seed,
        response_timeout_ms: hub.options.response_timeout_ms,
        bot_delay_ms: hub.options.bot_delay_ms,
    };
    let metrics = hub.metrics.clone();
    tokio::spawn(run_room(room, rx, config, metrics));
    hub.rooms
        .write()
        .await
        .insert(code, Arc::new(RoomHandle { tx }));
}

async fn new_room_code(hub: &Hub) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ";
    for _ in 0..50 {
        let mut code = String::new();
        for _ in 0..4 {
            let idx = (rand_u8() as usize) % ALPHABET.len();
            code.push(ALPHABET[idx] as char);
        }
        if !hub.rooms.read().await.contains_key(&code) {
            return code;
        }
    }
    "ZZZZ".into()
}

fn new_id(prefix: &str) -> String {
    format!("{prefix}_{}", uuid::Uuid::new_v4().simple())
}

fn new_token() -> String {
    format!("{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple())
}

fn rand_u8() -> u8 {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(1);
    (nanos % 251) as u8
}

pub async fn serve_forever(options: ServerOptions) -> Result<(), String> {
    let server = start_server(options).await?;
    tracing::info!("Coup server listening on port {}", server.port);
    wait_for_shutdown().await;
    server.close().await;
    Ok(())
}

async fn wait_for_shutdown() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        let mut term = signal(SignalKind::terminate()).expect("sigterm");
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = term.recv() => {}
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}
