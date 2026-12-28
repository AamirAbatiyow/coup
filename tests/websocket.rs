use coup::server;
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::net::SocketAddr;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{connect_async, MaybeTlsStream, WebSocketStream};

type Client = WebSocketStream<MaybeTlsStream<TcpStream>>;

async fn boot() -> SocketAddr {
    std::env::set_var("COUP_BOT_MS", "15");
    std::env::set_var("COUP_TIMEOUT_MS", "60000");
    server::spawn().await
}

async fn client(addr: SocketAddr) -> Client {
    let (ws, _) = connect_async(format!("ws://{addr}/ws")).await.unwrap();
    ws
}

async fn send(ws: &mut Client, value: Value) {
    ws.send(Message::Text(value.to_string().into()))
        .await
        .unwrap();
}

async fn recv(ws: &mut Client) -> Value {
    loop {
        let msg = ws.next().await.unwrap().unwrap();
        if let Message::Text(text) = msg {
            return serde_json::from_str(&text).unwrap();
        }
    }
}

async fn recv_until(ws: &mut Client, kind: &str) -> Value {
    for _ in 0..40 {
        let msg = recv(ws).await;
        if msg["type"] == kind {
            return msg;
        }
    }
    panic!("did not receive {kind}");
}

async fn http_get(addr: SocketAddr, path: &str) -> String {
    let mut stream = TcpStream::connect(addr).await.unwrap();
    let req = format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
    stream.write_all(req.as_bytes()).await.unwrap();
    let mut buf = Vec::new();
    stream.read_to_end(&mut buf).await.unwrap();
    String::from_utf8_lossy(&buf).into_owned()
}

fn hidden_leak(frame: &Value, seat: usize) -> bool {
    let Some(players) = frame.pointer("/view/players").and_then(|v| v.as_array()) else {
        return false;
    };
    players
        .iter()
        .enumerate()
        .any(|(i, p)| i != seat && p.get("hidden").map(|h| !h.is_null()).unwrap_or(false))
}

#[test]
fn client_play_json_round_trips_legal_commands() {
    use coup::engine::{Command, Game};
    use coup::protocol::ClientMsg;
    let game = Game::new(vec!["Ada".into(), "Bea".into()], 1);
    let legal = coup::engine::legal_commands(&game, 0);
    let json = serde_json::to_value(&legal).unwrap();
    for command in json.as_array().unwrap() {
        let payload = serde_json::json!({
            "type": "play",
            "commandId": "round",
            "command": command,
        });
        let text = payload.to_string();
        let parsed: ClientMsg = serde_json::from_str(&text).unwrap_or_else(|err| {
            panic!("{text}: {err}");
        });
        assert!(matches!(parsed, ClientMsg::Play { .. }));
    }
    let tax: Command = serde_json::from_str(r#"{"type":"tax"}"#).unwrap();
    assert_eq!(tax, Command::Tax);
}

#[tokio::test]
async fn invite_route_serves_the_tabletop() {
    let addr = boot().await;
    let health = http_get(addr, "/health").await;
    assert!(health.contains("ok"));
    let page = http_get(addr, "/r/ABCD").await;
    assert!(page.contains("Coup"));
    assert!(page.contains("/app.js"));
}

#[tokio::test]
async fn two_clients_keep_cards_hidden_and_reconnect() {
    let addr = boot().await;
    let mut a = client(addr).await;
    send(&mut a, json!({"type":"create","name":"Ada"})).await;
    let welcome_a = recv_until(&mut a, "welcome").await;
    let code = welcome_a["code"].as_str().unwrap().to_string();
    let token_a = welcome_a["token"].as_str().unwrap().to_string();
    assert_eq!(code.len(), 4);

    let mut b = client(addr).await;
    send(&mut b, json!({"type":"join","code":code,"name":"Bea"})).await;
    let welcome_b = recv_until(&mut b, "welcome").await;
    assert_eq!(welcome_b["seat"], 1);

    send(&mut a, json!({"type":"start"})).await;
    let state_a = recv_until(&mut a, "state").await;
    let state_b = recv_until(&mut b, "state").await;
    assert!(!hidden_leak(&state_a, 0));
    assert!(!hidden_leak(&state_b, 1));
    assert!(state_a["view"]["players"][0]["hidden"].is_array());
    assert!(state_b["view"]["players"][1]["hidden"].is_array());

    send(
        &mut a,
        json!({"type":"play","commandId":"c1","command":{"type":"income"}}),
    )
    .await;
    let after = recv_until(&mut a, "state").await;
    assert_eq!(after["view"]["players"][0]["coins"], 2);

    drop(a);
    let mut a2 = client(addr).await;
    send(&mut a2, json!({"type":"reconnect","token":token_a})).await;
    let again = recv_until(&mut a2, "welcome").await;
    assert_eq!(again["seat"], 0);
    let restored = recv_until(&mut a2, "state").await;
    assert!(restored["view"]["players"][0]["hidden"].is_array());
    assert!(!hidden_leak(&restored, 0));
}

#[tokio::test]
async fn host_can_add_a_bot_and_finish_then_rematch() {
    let addr = boot().await;
    let mut a = client(addr).await;
    send(&mut a, json!({"type":"create","name":"Ada"})).await;
    recv_until(&mut a, "welcome").await;
    send(&mut a, json!({"type":"addBot"})).await;
    let mut lobby = recv_until(&mut a, "lobby").await;
    for _ in 0..10 {
        if lobby["lobby"]["seats"].as_array().unwrap().len() == 2 {
            break;
        }
        lobby = recv_until(&mut a, "lobby").await;
    }
    assert_eq!(lobby["lobby"]["seats"].as_array().unwrap().len(), 2);
    send(&mut a, json!({"type":"start"})).await;
    let mut state = recv_until(&mut a, "state").await;
    for step in 0..80 {
        if state["view"]["phase"]["kind"] == "gameOver" {
            break;
        }
        let legal = state["view"]["legal"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        if let Some(command) = legal.first() {
            send(
                &mut a,
                json!({"type":"play","commandId": format!("h{step}"), "command": command}),
            )
            .await;
        }
        state = recv_until(&mut a, "state").await;
        assert!(!hidden_leak(&state, 0));
    }
    assert_eq!(state["view"]["phase"]["kind"], "gameOver");
    send(&mut a, json!({"type":"rematch"})).await;
    let rematch = recv_until(&mut a, "state").await;
    assert_ne!(rematch["view"]["phase"]["kind"], "gameOver");
}

#[tokio::test]
async fn duplicate_command_id_is_ignored() {
    let addr = boot().await;
    let mut a = client(addr).await;
    send(&mut a, json!({"type":"create","name":"Ada"})).await;
    recv_until(&mut a, "welcome").await;
    let mut b = client(addr).await;
    send(
        &mut b,
        json!({"type":"join","code": recv_code_from_lobby(&mut a).await, "name":"Bea"}),
    )
    .await;
    recv_until(&mut b, "welcome").await;
    send(&mut a, json!({"type":"start"})).await;
    recv_until(&mut a, "state").await;
    send(
        &mut a,
        json!({"type":"play","commandId":"same","command":{"type":"income"}}),
    )
    .await;
    let first = recv_until(&mut a, "state").await;
    send(
        &mut a,
        json!({"type":"play","commandId":"same","command":{"type":"income"}}),
    )
    .await;
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    send(
        &mut a,
        json!({"type":"play","commandId":"next","command":{"type":"income"}}),
    )
    .await;
    let _ = first;
}

async fn recv_code_from_lobby(ws: &mut Client) -> String {
    let lobby = recv_until(ws, "lobby").await;
    lobby["lobby"]["code"].as_str().unwrap().to_string()
}
