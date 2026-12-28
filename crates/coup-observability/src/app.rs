use crate::config::Config;
use crate::health::Health;
use crate::logging::init_tracing;
use crate::metrics::Metrics;
use crate::rooms::{RoomError, RoomRegistry};
use crate::shutdown::{wait_for_shutdown_signal, Drain};
use crate::snapshot::open_store;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::json;
use std::net::SocketAddr;
use std::time::Instant;
use tokio::net::TcpListener;
use tracing::{info, warn};

#[derive(Clone)]
pub struct AppState {
    pub health: Health,
    pub metrics: Metrics,
    pub rooms: RoomRegistry,
    pub drain: Drain,
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/", get(root))
        .route("/healthz", get(healthz))
        .route("/readyz", get(readyz))
        .route("/metrics", get(metrics))
        .route("/rooms", get(list_rooms).post(create_room))
        .route("/rooms/:room_id", get(get_room))
        .route("/rooms/:room_id/start", post(start_room))
        .route("/rooms/:room_id/complete", post(complete_room))
        .route("/ws/:room_id", get(ws_upgrade))
        .with_state(state)
}

pub async fn serve(config: Config) -> anyhow::Result<SocketAddr> {
    init_tracing(&config);
    let store = open_store(&config)?;
    let metrics = Metrics::new()?;
    let rooms = RoomRegistry::restore(store, metrics.clone())?;
    let health = Health::new();
    let drain = Drain::new(
        health.clone(),
        rooms.clone(),
        metrics.clone(),
        config.drain_timeout,
    );
    let state = AppState {
        health: health.clone(),
        metrics,
        rooms: rooms.clone(),
        drain: drain.clone(),
    };

    let listener = TcpListener::bind(config.bind).await?;
    let addr = listener.local_addr()?;
    health.set_ready(true);
    info!(%addr, rooms = rooms.active_rooms(), "coup-server ready");

    let app = router(state);
    let drain_for_signal = drain.clone();
    axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            wait_for_shutdown_signal().await;
            drain_for_signal.begin().await;
        })
        .await?;
    rooms.persist_all()?;
    rooms.flush()?;
    info!("coup-server stopped");
    Ok(addr)
}

pub async fn serve_with_listener(
    listener: TcpListener,
    state: AppState,
    shutdown: impl std::future::Future<Output = ()> + Send + 'static,
) -> anyhow::Result<()> {
    state.health.set_ready(true);
    axum::serve(listener, router(state))
        .with_graceful_shutdown(shutdown)
        .await?;
    Ok(())
}

async fn root() -> impl IntoResponse {
    Json(json!({
        "service": "coup",
        "healthz": "/healthz",
        "readyz": "/readyz",
        "metrics": "/metrics"
    }))
}

async fn healthz(State(state): State<AppState>) -> impl IntoResponse {
    Json(state.health.live_body())
}

async fn readyz(State(state): State<AppState>) -> impl IntoResponse {
    let store_ok = state.rooms.ping_store().is_ok();
    if !store_ok {
        state.metrics.inc_error("snapshot");
    }
    let (ok, body) = state.health.ready_body(store_ok);
    let status = if ok {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    (status, Json(body))
}

async fn metrics(State(state): State<AppState>) -> impl IntoResponse {
    match state.metrics.render() {
        Ok(body) => (
            StatusCode::OK,
            [("content-type", "text/plain; version=0.0.4")],
            body,
        )
            .into_response(),
        Err(err) => {
            state.metrics.inc_error("metrics");
            warn!(error = %err, "failed to render metrics");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

#[derive(Debug, Deserialize)]
struct CreateRoomBody {
    room_id: Option<String>,
}

async fn create_room(
    State(state): State<AppState>,
    body: Option<Json<CreateRoomBody>>,
) -> Result<impl IntoResponse, ApiError> {
    let room_id = body.and_then(|Json(body)| body.room_id);
    let view = state.rooms.create(room_id).map_err(ApiError::from)?;
    Ok((StatusCode::OK, Json(view)))
}

async fn list_rooms(State(state): State<AppState>) -> impl IntoResponse {
    Json(state.rooms.list())
}

async fn get_room(
    State(state): State<AppState>,
    Path(room_id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    state
        .rooms
        .get(&room_id)
        .map(Json)
        .ok_or(ApiError(RoomError::NotFound))
}

async fn start_room(
    State(state): State<AppState>,
    Path(room_id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    Ok(Json(state.rooms.start(&room_id)?))
}

async fn complete_room(
    State(state): State<AppState>,
    Path(room_id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    Ok(Json(state.rooms.complete(&room_id)?))
}

#[derive(Debug, Deserialize)]
struct WsQuery {
    player_id: String,
    name: Option<String>,
}

async fn ws_upgrade(
    State(state): State<AppState>,
    Path(room_id): Path<String>,
    Query(query): Query<WsQuery>,
    ws: WebSocketUpgrade,
) -> Result<Response, ApiError> {
    if state.drain.is_draining() || state.rooms.is_draining() {
        return Err(ApiError(RoomError::Draining));
    }
    let name = query.name.unwrap_or_else(|| query.player_id.clone());
    state.rooms.join(&room_id, &query.player_id, &name)?;
    let player_id = query.player_id;
    Ok(ws.on_upgrade(move |socket| handle_socket(socket, state, room_id, player_id)))
}

async fn handle_socket(socket: WebSocket, state: AppState, room_id: String, player_id: String) {
    let mut drain_rx = state.drain.subscribe();
    let (mut sink, mut stream) = socket.split();
    let _ = sink
        .send(Message::Text(
            json!({"type":"welcome","room_id": room_id, "player_id": player_id}).to_string(),
        ))
        .await;

    loop {
        tokio::select! {
            _ = drain_rx.changed() => {
                if *drain_rx.borrow() {
                    let _ = sink.send(Message::Close(None)).await;
                    break;
                }
            }
            incoming = stream.next() => {
                let started = Instant::now();
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        let reply = handle_text(&state, &room_id, &text);
                        if sink.send(Message::Text(reply)).await.is_err() {
                            state.metrics.inc_error("ws");
                            break;
                        }
                    }
                    Some(Ok(Message::Ping(payload))) => {
                        if sink.send(Message::Pong(payload)).await.is_err() {
                            state.metrics.inc_error("ws");
                            break;
                        }
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Ok(_)) => {}
                    Some(Err(err)) => {
                        state.metrics.inc_error("ws");
                        warn!(error = %err, "websocket error");
                        break;
                    }
                }
                state.metrics.observe_ws_latency(started.elapsed().as_secs_f64());
            }
        }
    }

    state.rooms.disconnect(&room_id, &player_id);
}

fn handle_text(state: &AppState, room_id: &str, text: &str) -> String {
    let parsed: serde_json::Value = match serde_json::from_str(text) {
        Ok(value) => value,
        Err(_) => {
            state.metrics.inc_error("protocol");
            return json!({"type":"error","error":"invalid_json"}).to_string();
        }
    };
    match parsed.get("type").and_then(|v| v.as_str()) {
        Some("ping") => json!({"type":"pong","t": parsed.get("t")}).to_string(),
        Some("start") => match state.rooms.start(room_id) {
            Ok(view) => json!({"type":"room","room": view}).to_string(),
            Err(err) => {
                state.metrics.inc_error("room");
                json!({"type":"error","error": err.to_string()}).to_string()
            }
        },
        Some("complete") => match state.rooms.complete(room_id) {
            Ok(view) => json!({"type":"room","room": view}).to_string(),
            Err(err) => {
                state.metrics.inc_error("room");
                json!({"type":"error","error": err.to_string()}).to_string()
            }
        },
        _ => {
            state.metrics.inc_error("protocol");
            json!({"type":"error","error":"unknown_type"}).to_string()
        }
    }
}

struct ApiError(RoomError);

impl From<RoomError> for ApiError {
    fn from(value: RoomError) -> Self {
        Self(value)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = match self.0 {
            RoomError::Draining => StatusCode::SERVICE_UNAVAILABLE,
            RoomError::NotFound => StatusCode::NOT_FOUND,
            RoomError::Full | RoomError::Invalid => StatusCode::BAD_REQUEST,
            RoomError::Snapshot(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        (status, Json(json!({"error": self.0.to_string()}))).into_response()
    }
}

pub fn build_state(config: &Config) -> anyhow::Result<AppState> {
    let store = open_store(config)?;
    let metrics = Metrics::new()?;
    let rooms = RoomRegistry::restore(store, metrics.clone())?;
    let health = Health::new();
    let drain = Drain::new(
        health.clone(),
        rooms.clone(),
        metrics.clone(),
        config.drain_timeout,
    );
    Ok(AppState {
        health,
        metrics,
        rooms,
        drain,
    })
}
