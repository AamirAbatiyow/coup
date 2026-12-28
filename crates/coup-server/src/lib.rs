mod bot;
mod hub;
mod protocol;
mod room;
mod snapshot;

use std::net::SocketAddr;
use std::sync::Arc;

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, State};
use axum::http::{header, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use crate::hub::{normalize_code, Hub};
use crate::protocol::{parse_client, ServerMsg};
use crate::room::{new_conn_id, Config, RoomMsg};

pub use hub::Hub as RoomHub;
pub use room::Config as ServerConfig;

const INDEX: &str = include_str!("../static/index.html");
const APP_JS: &str = include_str!("../static/app.js");
const STYLE: &str = include_str!("../static/style.css");

pub fn app(hub: Arc<Hub>) -> Router {
    Router::new()
        .route("/", get(index))
        .route("/r/{code}", get(invite))
        .route("/app.js", get(app_js))
        .route("/style.css", get(style_css))
        .route("/health", get(|| async { "ok" }))
        .route("/ws", get(ws_upgrade))
        .with_state(hub)
}

pub async fn serve(listener: TcpListener, config: Config) -> std::io::Result<()> {
    let hub = Hub::new(config);
    axum::serve(listener, app(hub)).await
}

pub async fn spawn_test_server(config: Config) -> (SocketAddr, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    let handle = tokio::spawn(async move {
        let _ = serve(listener, config).await;
    });
    (addr, handle)
}

async fn index() -> Html<&'static str> {
    Html(INDEX)
}

async fn invite(Path(code): Path<String>) -> Response {
    if normalize_code(&code).is_some() {
        Html(INDEX).into_response()
    } else {
        (StatusCode::NOT_FOUND, "unknown room link").into_response()
    }
}

async fn app_js() -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "application/javascript")], APP_JS)
}

async fn style_css() -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "text/css")], STYLE)
}

async fn ws_upgrade(ws: WebSocketUpgrade, State(hub): State<Arc<Hub>>) -> impl IntoResponse {
    ws.on_upgrade(move |socket| client_session(socket, hub))
}

async fn client_session(socket: WebSocket, hub: Arc<Hub>) {
    let (mut sink, mut stream) = socket.split();
    let (out_tx, mut out_rx) = mpsc::channel::<ServerMsg>(64);
    let writer = tokio::spawn(async move {
        while let Some(msg) = out_rx.recv().await {
            let Ok(text) = serde_json::to_string(&msg) else {
                break;
            };
            if sink.send(Message::Text(text.into())).await.is_err() {
                break;
            }
        }
    });

    let conn = new_conn_id();
    let mut seated: Option<(crate::room::RoomHandle, coup_engine::PlayerId)> = None;

    while let Some(Ok(frame)) = stream.next().await {
        let text = match frame {
            Message::Text(t) => t.to_string(),
            Message::Close(_) => break,
            Message::Ping(_) | Message::Pong(_) | Message::Binary(_) => continue,
        };
        let parsed = match parse_client(&text) {
            Ok(msg) => msg,
            Err(err) => {
                let _ = out_tx.send(ServerMsg::error("", "bad_json", err)).await;
                continue;
            }
        };

        if seated.is_none() {
            if !parsed.is_handshake() {
                let _ = out_tx
                    .send(ServerMsg::error(
                        parsed.command_id(),
                        "handshake_required",
                        "create, join, or reconnect first",
                    ))
                    .await;
                continue;
            }
            match hub.handshake(parsed, out_tx.clone(), conn).await {
                Ok(info) => {
                    if let Some(handle) = hub.get(&info.code) {
                        seated = Some((handle, info.player));
                    }
                }
                Err(err) => {
                    let _ = out_tx.send(err).await;
                }
            }
            continue;
        }

        let (handle, player) = seated.as_ref().unwrap();
        if parsed.is_handshake() {
            let _ = out_tx
                .send(ServerMsg::error(
                    parsed.command_id(),
                    "already_seated",
                    "already in a room",
                ))
                .await;
            continue;
        }
        let command_id = parsed.command_id().to_string();
        let (tx, rx) = tokio::sync::oneshot::channel();
        if handle
            .tx
            .send(RoomMsg::Command {
                player: *player,
                msg: parsed,
                reply: tx,
            })
            .await
            .is_err()
        {
            let _ = out_tx
                .send(ServerMsg::error(command_id, "room_gone", "room closed"))
                .await;
            break;
        }
        match rx.await {
            Ok(reply) => {
                let _ = out_tx.send(reply).await;
            }
            Err(_) => {
                let _ = out_tx
                    .send(ServerMsg::error(command_id, "room_gone", "room closed"))
                    .await;
                break;
            }
        }
    }

    if let Some((handle, player)) = seated {
        let _ = handle.tx.send(RoomMsg::Disconnect { player, conn }).await;
    }
    writer.abort();
}

pub fn parse_bind() -> SocketAddr {
    let port = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8080);
    SocketAddr::from(([0, 0, 0, 0], port))
}
