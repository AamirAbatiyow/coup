use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

use coup_security::leak::{scan_frame, LeakContext};
use coup_security::server::{bind, BoundServer};
use coup_security::SecurityConfig;

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

struct Client {
    ws: Ws,
    player_id: String,
    token: String,
    room: String,
    inbox: Vec<Value>,
}

async fn boot() -> BoundServer {
    bind("127.0.0.1:0".parse().unwrap(), SecurityConfig::for_tests())
        .await
        .expect("bind")
}

fn ws_url(server: &BoundServer) -> String {
    format!("ws://{}/ws", server.addr)
}

fn origin_for(server: &BoundServer) -> String {
    format!("http://127.0.0.1:{}", server.addr.port())
}

async fn connect_with_origin(server: &BoundServer, origin: Option<&str>) -> Result<Ws, String> {
    let mut request = ws_url(server)
        .into_client_request()
        .map_err(|e| e.to_string())?;
    if let Some(origin) = origin {
        request.headers_mut().insert(
            "Origin",
            HeaderValue::from_str(origin).map_err(|e| e.to_string())?,
        );
    }
    match tokio_tungstenite::connect_async(request).await {
        Ok((ws, _)) => Ok(ws),
        Err(err) => Err(err.to_string()),
    }
}

async fn connect(server: &BoundServer) -> Ws {
    connect_with_origin(server, Some(&origin_for(server)))
        .await
        .expect("connect")
}

async fn send_json(ws: &mut Ws, value: Value) {
    ws.send(Message::Text(value.to_string()))
        .await
        .expect("send");
}

async fn recv_value(ws: &mut Ws) -> Value {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
    loop {
        let left = deadline.saturating_duration_since(tokio::time::Instant::now());
        let message = tokio::time::timeout(left, ws.next())
            .await
            .expect("recv timeout")
            .expect("stream ended")
            .expect("ws error");
        match message {
            Message::Text(text) => return serde_json::from_str(&text).expect("json"),
            Message::Ping(_) | Message::Pong(_) | Message::Frame(_) => {}
            Message::Close(_) => panic!("closed"),
            Message::Binary(_) => panic!("binary"),
        }
    }
}

async fn recv_until(ws: &mut Ws, pred: impl Fn(&Value) -> bool) -> Value {
    for _ in 0..20 {
        let value = recv_value(ws).await;
        if pred(&value) {
            return value;
        }
    }
    panic!("expected frame not received");
}

impl Client {
    async fn create(server: &BoundServer, name: &str) -> Self {
        let mut ws = connect(server).await;
        send_json(&mut ws, json!({"type":"create","name":name})).await;
        let welcome = recv_until(&mut ws, |v| v["type"] == "welcome").await;
        let snapshot = recv_until(&mut ws, |v| v["type"] == "snapshot").await;
        Self {
            ws,
            player_id: welcome["playerId"].as_str().unwrap().to_string(),
            token: welcome["sessionToken"].as_str().unwrap().to_string(),
            room: welcome["room"].as_str().unwrap().to_string(),
            inbox: vec![welcome, snapshot],
        }
    }

    async fn join(server: &BoundServer, room: &str, name: &str) -> Self {
        let mut ws = connect(server).await;
        send_json(&mut ws, json!({"type":"join","room":room,"name":name})).await;
        let welcome = recv_until(&mut ws, |v| v["type"] == "welcome").await;
        let snapshot = recv_until(&mut ws, |v| v["type"] == "snapshot").await;
        Self {
            ws,
            player_id: welcome["playerId"].as_str().unwrap().to_string(),
            token: welcome["sessionToken"].as_str().unwrap().to_string(),
            room: welcome["room"].as_str().unwrap().to_string(),
            inbox: vec![welcome, snapshot],
        }
    }

    async fn send(&mut self, value: Value) {
        send_json(&mut self.ws, value).await;
    }

    async fn recv(&mut self) -> Value {
        let value = recv_value(&mut self.ws).await;
        self.inbox.push(value.clone());
        value
    }

    async fn recv_until(&mut self, pred: impl Fn(&Value) -> bool) -> Value {
        for _ in 0..20 {
            let value = self.recv().await;
            if pred(&value) {
                return value;
            }
        }
        panic!("expected frame not received");
    }

    fn own_card_ids(&self) -> Vec<String> {
        self.inbox
            .iter()
            .rev()
            .find_map(|frame| {
                frame
                    .pointer("/view/you/cards")
                    .and_then(Value::as_array)
                    .map(|cards| {
                        cards
                            .iter()
                            .filter_map(|card| card.get("id").and_then(Value::as_str))
                            .map(str::to_string)
                            .collect::<Vec<_>>()
                    })
            })
            .unwrap_or_default()
    }
}

async fn two_player_game(server: &BoundServer) -> (Client, Client) {
    let mut alice = Client::create(server, "alice").await;
    let bob = Client::join(server, &alice.room, "bob").await;
    alice.recv_until(|v| v["type"] == "snapshot").await;
    alice
        .send(json!({"type":"start","commandId":"start-1"}))
        .await;
    (alice, bob)
}

#[tokio::test]
async fn rejects_foreign_and_missing_origin() {
    let server = boot().await;
    let foreign = connect_with_origin(&server, Some("https://evil.example")).await;
    assert!(foreign.is_err(), "foreign origin completed the handshake");
    let missing = connect_with_origin(&server, None).await;
    assert!(missing.is_err(), "missing origin completed the handshake");
    server.shutdown().await;
}

#[tokio::test]
async fn rejects_malformed_frames() {
    let server = boot().await;
    let mut client = Client::create(&server, "alice").await;
    client.send(json!("not-an-object")).await;
    let err = client.recv_until(|v| v["type"] == "error").await;
    assert_eq!(err["code"], "malformed");

    client.ws.send(Message::Text("{".into())).await.unwrap();
    let err = client.recv_until(|v| v["type"] == "error").await;
    assert_eq!(err["code"], "malformed");

    client
        .ws
        .send(Message::Binary(vec![1, 2, 3, 4]))
        .await
        .unwrap();
    let err = client.recv_until(|v| v["type"] == "error").await;
    assert_eq!(err["code"], "malformed");
    server.shutdown().await;
}

#[tokio::test]
async fn rejects_oversized_payloads_and_deep_json() {
    let server = boot().await;
    let mut client = Client::create(&server, "alice").await;
    let huge = "x".repeat(SecurityConfig::for_tests().max_frame_bytes + 64);
    let send = client.ws.send(Message::Text(huge)).await;
    if send.is_ok() {
        let outcome = tokio::time::timeout(Duration::from_secs(2), client.ws.next()).await;
        match outcome {
            Ok(Some(Ok(Message::Text(text)))) => {
                let value: Value = serde_json::from_str(&text).unwrap();
                assert_eq!(value["code"], "frame_too_large");
            }
            Ok(Some(Ok(Message::Close(_)))) | Ok(None) | Err(_) | Ok(Some(Err(_))) => {}
            other => panic!("unexpected oversized outcome: {other:?}"),
        }
    }

    let mut client = Client::create(&server, "carol").await;
    let deep = format!("{}1{}", "{\"a\":".repeat(12), "}".repeat(12));
    client.ws.send(Message::Text(deep)).await.unwrap();
    let err = client.recv_until(|v| v["type"] == "error").await;
    assert_eq!(err["code"], "json_too_deep");
    server.shutdown().await;
}

#[tokio::test]
async fn rejects_spoofed_player_ids() {
    let server = boot().await;
    let (mut alice, mut bob) = two_player_game(&server).await;
    alice
        .recv_until(|v| v.pointer("/view/phase") == Some(&json!("awaiting_action")))
        .await;
    bob.recv_until(|v| v.pointer("/view/phase") == Some(&json!("awaiting_action")))
        .await;

    bob.send(json!({
        "type":"command",
        "commandId":"spoof-1",
        "playerId": alice.player_id,
        "command":{"type":"action","action":"income"}
    }))
    .await;
    let err = bob.recv_until(|v| v["type"] == "error").await;
    assert_eq!(err["code"], "spoofed_player");
    server.shutdown().await;
}

#[tokio::test]
async fn rejects_replayed_commands() {
    let server = boot().await;
    let (mut alice, mut bob) = two_player_game(&server).await;
    alice
        .recv_until(|v| v.pointer("/view/phase") == Some(&json!("awaiting_action")))
        .await;
    bob.recv_until(|v| v.pointer("/view/phase") == Some(&json!("awaiting_action")))
        .await;

    let command = json!({
        "type":"command",
        "commandId":"income-1",
        "command":{"type":"action","action":"income"}
    });
    alice.send(command.clone()).await;
    alice
        .recv_until(|v| v.pointer("/view/you/coins").and_then(Value::as_i64) == Some(2))
        .await;
    alice.send(command).await;
    let err = alice.recv_until(|v| v["type"] == "error").await;
    assert_eq!(err["code"], "replay");
    server.shutdown().await;
}

#[tokio::test]
async fn rejects_out_of_turn_and_wrong_phase() {
    let server = boot().await;
    let mut alice = Client::create(&server, "alice").await;
    alice
        .send(json!({
            "type":"command",
            "commandId":"early",
            "command":{"type":"action","action":"income"}
        }))
        .await;
    let err = alice.recv_until(|v| v["type"] == "error").await;
    assert_eq!(err["code"], "wrong_phase");

    let mut bob = Client::join(&server, &alice.room, "bob").await;
    alice.recv_until(|v| v["type"] == "snapshot").await;
    alice
        .send(json!({"type":"start","commandId":"start-1"}))
        .await;
    alice
        .recv_until(|v| v.pointer("/view/phase") == Some(&json!("awaiting_action")))
        .await;
    bob.recv_until(|v| v.pointer("/view/phase") == Some(&json!("awaiting_action")))
        .await;

    bob.send(json!({
        "type":"command",
        "commandId":"bob-income",
        "command":{"type":"action","action":"income"}
    }))
    .await;
    let err = bob.recv_until(|v| v["type"] == "error").await;
    assert_eq!(err["code"], "out_of_turn");

    alice
        .send(json!({"type":"start","commandId":"start-2"}))
        .await;
    let err = alice.recv_until(|v| v["type"] == "error").await;
    assert_eq!(err["code"], "wrong_phase");
    server.shutdown().await;
}

#[tokio::test]
async fn rejects_connection_floods() {
    let server = boot().await;
    let origin = origin_for(&server);
    let mut accepted = 0;
    let mut limited = 0;
    for _ in 0..20 {
        match connect_with_origin(&server, Some(&origin)).await {
            Ok(mut ws) => {
                send_json(&mut ws, json!({"type":"create","name":"flood"})).await;
                match tokio::time::timeout(Duration::from_millis(400), recv_value(&mut ws)).await {
                    Ok(frame) if frame["code"] == "rate_limited" => limited += 1,
                    Ok(_) => accepted += 1,
                    Err(_) => limited += 1,
                }
            }
            Err(_) => limited += 1,
        }
    }
    assert!(limited > 0, "flood was not limited: accepted={accepted}");
    assert!(accepted <= 8, "burst allowed too many connects: {accepted}");
    server.shutdown().await;
}

#[tokio::test]
async fn scans_live_frames_for_hidden_card_leaks() {
    let server = boot().await;
    let (mut alice, mut bob) = two_player_game(&server).await;
    alice
        .recv_until(|v| v.pointer("/view/phase") == Some(&json!("awaiting_action")))
        .await;
    bob.recv_until(|v| v.pointer("/view/phase") == Some(&json!("awaiting_action")))
        .await;

    alice
        .send(json!({
            "type":"command",
            "commandId":"tax-1",
            "command":{"type":"action","action":"tax"}
        }))
        .await;
    alice
        .recv_until(|v| v.pointer("/view/phase") == Some(&json!("awaiting_response")))
        .await;
    bob.recv_until(|v| v.pointer("/view/phase") == Some(&json!("awaiting_response")))
        .await;
    bob.send(json!({
        "type":"command",
        "commandId":"pass-1",
        "command":{"type":"pass"}
    }))
    .await;
    alice
        .recv_until(|v| v.pointer("/view/phase") == Some(&json!("awaiting_action")))
        .await;
    bob.recv_until(|v| v.pointer("/view/phase") == Some(&json!("awaiting_action")))
        .await;

    let alice_cards = alice.own_card_ids();
    let bob_cards = bob.own_card_ids();
    assert_eq!(alice_cards.len(), 2);
    assert_eq!(bob_cards.len(), 2);

    let mut scanned = 0usize;
    for frame in &alice.inbox {
        let raw = frame.to_string();
        scan_frame(
            &raw,
            &LeakContext {
                viewer_id: alice.player_id.clone(),
                hidden_card_ids: bob_cards.clone(),
                foreign_session_tokens: vec![bob.token.clone()],
            },
        )
        .unwrap_or_else(|leak| panic!("alice frame leaked {leak:?}: {raw}"));
        scanned += 1;
    }
    for frame in &bob.inbox {
        let raw = frame.to_string();
        scan_frame(
            &raw,
            &LeakContext {
                viewer_id: bob.player_id.clone(),
                hidden_card_ids: alice_cards.clone(),
                foreign_session_tokens: vec![alice.token.clone()],
            },
        )
        .unwrap_or_else(|leak| panic!("bob frame leaked {leak:?}: {raw}"));
        scanned += 1;
    }
    assert!(scanned >= 8, "expected a live frame scan, got {scanned}");
    server.shutdown().await;
}
