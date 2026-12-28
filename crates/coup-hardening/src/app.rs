use std::sync::Arc;
use std::time::Duration;

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::middleware;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use futures_util::{SinkExt, StreamExt};

use crate::config::HardeningConfig;
use crate::middleware::{harden, HardeningState, WsSlot};

pub fn hardened_router(config: HardeningConfig) -> Router {
    let state = Arc::new(HardeningState::new(config));
    Router::new()
        .route("/health", get(health))
        .route("/ws", get(ws_upgrade))
        .route("/slow", get(slow))
        .layer(middleware::from_fn_with_state(state.clone(), harden))
        .with_state(state)
}

async fn health() -> impl IntoResponse {
    (StatusCode::OK, "ok")
}

async fn slow() -> impl IntoResponse {
    tokio::time::sleep(Duration::from_millis(400)).await;
    (StatusCode::OK, "slow")
}

async fn ws_upgrade(
    State(_state): State<Arc<HardeningState>>,
    ws: WebSocketUpgrade,
    request: Request,
) -> Response {
    let Some(guard) = request.extensions().get::<WsSlot>().and_then(WsSlot::take) else {
        return (StatusCode::INTERNAL_SERVER_ERROR, "missing websocket slot").into_response();
    };

    ws.on_upgrade(move |socket| async move {
        let _guard = guard;
        echo(socket).await;
    })
}

async fn echo(socket: WebSocket) {
    let (mut sink, mut stream) = socket.split();
    while let Some(Ok(message)) = stream.next().await {
        match message {
            Message::Close(_) => break,
            Message::Ping(payload) => {
                if sink.send(Message::Pong(payload)).await.is_err() {
                    break;
                }
            }
            other => {
                if sink.send(other).await.is_err() {
                    break;
                }
            }
        }
    }
}
