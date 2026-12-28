mod common;

use common::{spawn, ws_request};
use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::tungstenite::Message;

#[tokio::test]
async fn websocket_accepts_allowlisted_origin() {
    let server = spawn().await;
    let request = ws_request(&server.ws_url, Some("https://coup.test"));
    let (mut socket, response) = tokio_tungstenite::connect_async(request)
        .await
        .expect("allowlisted websocket");
    assert_eq!(response.status(), 101);

    socket
        .send(Message::Text("ping".into()))
        .await
        .expect("send");
    let echoed = socket.next().await.expect("echo").expect("frame");
    assert_eq!(echoed, Message::Text("ping".into()));
}

#[tokio::test]
async fn websocket_rejects_foreign_origin() {
    let server = spawn().await;
    let request = ws_request(&server.ws_url, Some("https://evil.test"));
    let err = tokio_tungstenite::connect_async(request)
        .await
        .expect_err("foreign origin must fail");
    let message = err.to_string();
    assert!(
        message.contains("403") || message.contains("Forbidden"),
        "expected 403, got {message}"
    );
}

#[tokio::test]
async fn websocket_rejects_missing_origin_in_production() {
    let server = spawn().await;
    let request = ws_request(&server.ws_url, None);
    let err = tokio_tungstenite::connect_async(request)
        .await
        .expect_err("missing origin must fail");
    let message = err.to_string();
    assert!(
        message.contains("403") || message.contains("Forbidden"),
        "expected 403, got {message}"
    );
}

#[tokio::test]
async fn websocket_rejects_null_origin() {
    let server = spawn().await;
    let request = ws_request(&server.ws_url, Some("null"));
    let err = tokio_tungstenite::connect_async(request)
        .await
        .expect_err("null origin must fail");
    let message = err.to_string();
    assert!(
        message.contains("403") || message.contains("Forbidden"),
        "expected 403, got {message}"
    );
}
