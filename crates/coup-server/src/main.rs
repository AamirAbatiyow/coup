mod hub;

use std::sync::Arc;

use axum::extract::ws::{Message, WebSocket};
use axum::extract::{Query, State, WebSocketUpgrade};
use axum::response::IntoResponse;
use axum::routing::get;
use axum::Router;
use clap::Parser;
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use tokio::sync::mpsc;
use tracing::{info, warn};

use coup_core::{decode_client, ClientMsg, Codec, ServerMsg};

use crate::hub::{Hub, LockMode, Outbound};

#[derive(Parser, Debug, Clone)]
#[command(name = "coup-server")]
struct Args {
    #[arg(long, default_value = "127.0.0.1:8080")]
    bind: String,
    #[arg(long, default_value = "per-room")]
    lock: String,
    #[arg(long, default_value = "json")]
    codec: String,
}

#[derive(Clone)]
struct AppState {
    hub: Arc<Hub>,
    default_codec: Codec,
}

#[derive(Deserialize)]
struct WsQuery {
    codec: Option<String>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("error")),
        )
        .init();
    let args = Args::parse();
    let lock = match args.lock.as_str() {
        "global" => LockMode::Global,
        _ => LockMode::PerRoom,
    };
    let codec = Codec::parse(&args.codec);
    let hub = Arc::new(Hub::new(lock, codec));
    let state = AppState {
        hub: hub.clone(),
        default_codec: codec,
    };
    let app = Router::new()
        .route("/health", get(health))
        .route("/metrics", get(metrics))
        .route("/ws", get(ws_upgrade))
        .with_state(state);
    let listener = tokio::net::TcpListener::bind(&args.bind).await?;
    let addr = listener.local_addr()?;
    println!("LISTEN {addr}");
    info!("listening on {addr}");
    axum::serve(listener, app).await?;
    Ok(())
}

async fn health() -> &'static str {
    "ok"
}

async fn metrics(State(state): State<AppState>) -> impl IntoResponse {
    axum::Json(state.hub.metrics())
}

async fn ws_upgrade(
    ws: WebSocketUpgrade,
    Query(q): Query<WsQuery>,
    State(state): State<AppState>,
) -> impl IntoResponse {
    let codec = q
        .codec
        .as_deref()
        .map(Codec::parse)
        .unwrap_or(state.default_codec);
    ws.on_upgrade(move |socket| handle_socket(socket, state, codec))
}

async fn handle_socket(socket: WebSocket, state: AppState, codec: Codec) {
    let (mut sink, mut stream) = socket.split();
    let (tx, mut rx) = mpsc::unbounded_channel::<Outbound>();
    let conn_id = state.hub.connect(tx);
    let writer = tokio::spawn(async move {
        while let Some(out) = rx.recv().await {
            let msg = match out {
                Outbound::Text(s) => Message::Text(s),
                Outbound::Binary(b) => Message::Binary(b),
            };
            if sink.send(msg).await.is_err() {
                break;
            }
        }
    });

    while let Some(Ok(msg)) = stream.next().await {
        let bytes = match msg {
            Message::Text(t) => t.into_bytes(),
            Message::Binary(b) => b,
            Message::Ping(_) | Message::Pong(_) => continue,
            Message::Close(_) => break,
        };
        match decode_client(codec, &bytes) {
            Ok(ClientMsg::Ping { nonce }) => {
                let _ = send_msg(&state.hub, conn_id, codec, &ServerMsg::Pong { nonce });
            }
            Ok(other) => {
                if let Err(err) = state.hub.handle(conn_id, other) {
                    let _ = send_msg(
                        &state.hub,
                        conn_id,
                        codec,
                        &ServerMsg::Err {
                            msg: err.to_string(),
                        },
                    );
                }
            }
            Err(err) => {
                warn!("decode error: {err}");
                let _ = send_msg(&state.hub, conn_id, codec, &ServerMsg::Err { msg: err });
            }
        }
    }
    state.hub.disconnect(conn_id);
    writer.abort();
}

fn send_msg(hub: &Hub, conn_id: u64, codec: Codec, msg: &ServerMsg) -> anyhow::Result<()> {
    hub.send_to(conn_id, codec, msg)
}
