use std::time::{Duration, Instant};

use coup_server::{spawn_test_server, ServerConfig};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{connect_async, MaybeTlsStream, WebSocketStream};

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

struct Client {
    ws: Ws,
    player_id: String,
    token: String,
    code: String,
    last: Option<Value>,
    frames: Vec<Value>,
    cmd: u64,
}

impl Client {
    async fn connect(addr: std::net::SocketAddr) -> Self {
        let url = format!("ws://{addr}/ws");
        let (ws, _) = connect_async(url).await.expect("ws");
        Self {
            ws,
            player_id: String::new(),
            token: String::new(),
            code: String::new(),
            last: None,
            frames: Vec::new(),
            cmd: 0,
        }
    }

    fn next_id(&mut self) -> String {
        self.cmd += 1;
        format!("c{}", self.cmd)
    }

    async fn send(&mut self, mut msg: Value) {
        if msg.get("commandId").is_none() {
            msg["commandId"] = json!(self.next_id());
        }
        self.ws
            .send(Message::Text(msg.to_string().into()))
            .await
            .expect("send");
    }

    async fn send_raw(&mut self, text: &str) {
        self.ws
            .send(Message::Text(text.into()))
            .await
            .expect("send");
    }

    async fn recv(&mut self) -> Value {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let frame = tokio::time::timeout(left, self.ws.next())
                .await
                .expect("timeout")
                .expect("closed")
                .expect("frame");
            if let Message::Text(text) = frame {
                let value: Value = serde_json::from_str(&text).expect("json");
                self.frames.push(value.clone());
                if value["type"] == "welcome" {
                    self.player_id = value["playerId"].as_str().unwrap().to_string();
                    self.token = value["token"].as_str().unwrap().to_string();
                    self.code = value["code"].as_str().unwrap().to_string();
                }
                if value["type"] == "snapshot" {
                    self.last = Some(value["view"].clone());
                }
                return value;
            }
        }
    }

    async fn wait_type(&mut self, kind: &str) -> Value {
        loop {
            let msg = self.recv().await;
            if msg["type"] == kind {
                return msg;
            }
        }
    }

    async fn handshake(&mut self, msg: Value) {
        self.send(msg).await;
        let mut saw_welcome = false;
        let mut saw_snapshot = self.last.is_some();
        while !(saw_welcome && saw_snapshot) {
            let msg = self.recv().await;
            if msg["type"] == "welcome" {
                saw_welcome = true;
            }
            if msg["type"] == "snapshot" {
                saw_snapshot = true;
            }
            if msg["type"] == "error" {
                panic!("handshake error: {msg}");
            }
        }
    }

    async fn wait_snapshot(&mut self) -> Value {
        if let Some(view) = &self.last {
            return view.clone();
        }
        loop {
            let msg = self.recv().await;
            if msg["type"] == "snapshot" {
                return msg["view"].clone();
            }
        }
    }

    async fn drain(&mut self) {
        while let Ok(Some(Ok(Message::Text(text)))) =
            tokio::time::timeout(Duration::from_millis(8), self.ws.next()).await
        {
            let value: Value = serde_json::from_str(&text).unwrap();
            self.frames.push(value.clone());
            if value["type"] == "welcome" {
                self.player_id = value["playerId"].as_str().unwrap().to_string();
                self.token = value["token"].as_str().unwrap().to_string();
                self.code = value["code"].as_str().unwrap().to_string();
            }
            if value["type"] == "snapshot" {
                self.last = Some(value["view"].clone());
            }
        }
    }

    async fn command(&mut self, msg: Value) -> Value {
        let id = self.next_id();
        let mut msg = msg;
        msg["commandId"] = json!(id.clone());
        self.send(msg).await;
        let reply = loop {
            let reply = self.recv().await;
            if (reply["type"] == "ack" || reply["type"] == "error") && reply["commandId"] == id {
                break reply;
            }
        };
        self.drain().await;
        reply
    }

    fn view(&self) -> &Value {
        self.last.as_ref().expect("snapshot")
    }
}

fn test_config() -> ServerConfig {
    ServerConfig {
        stall: Duration::from_secs(90),
        bot_delay: Duration::ZERO,
    }
}

async fn boot() -> std::net::SocketAddr {
    spawn_test_server(test_config()).await.0
}

async fn table(addr: std::net::SocketAddr, n: usize) -> Vec<Client> {
    let mut clients = Vec::new();
    let mut host = Client::connect(addr).await;
    host.handshake(json!({"type":"create","name":"P0"})).await;
    let code = host.code.clone();
    clients.push(host);
    for i in 1..n {
        let mut c = Client::connect(addr).await;
        c.handshake(json!({"type":"join","code": code, "name": format!("P{i}")}))
            .await;
        clients.push(c);
    }
    let start = clients[0].command(json!({"type":"start"})).await;
    assert_eq!(start["type"], "ack", "{start}");
    for c in &mut clients {
        c.drain().await;
        c.wait_snapshot().await;
        assert_eq!(c.view()["started"], true);
    }
    clients
}

fn legal(view: &Value) -> Vec<Value> {
    view["game"]["legal"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

async fn play_hint(client: &mut Client, hint: &Value) -> Value {
    match hint["kind"].as_str().unwrap() {
        "income" | "foreignAid" | "tax" | "exchange" => {
            client
                .command(json!({"type":"act","action":{"kind": hint["kind"]}}))
                .await
        }
        "coup" | "assassinate" | "steal" => {
            let target = hint["targets"][0].as_str().unwrap();
            client
                .command(json!({"type":"act","action":{"kind": hint["kind"], "target": target}}))
                .await
        }
        "pass" => client.command(json!({"type":"pass"})).await,
        "challenge" => client.command(json!({"type":"challenge"})).await,
        "block" => {
            let claim = hint["claims"][0].as_str().unwrap();
            client.command(json!({"type":"block","claim": claim})).await
        }
        "prove" => {
            let idx = hint["cardIndexes"][0].as_u64().unwrap();
            client
                .command(json!({"type":"prove","cardIndex": idx}))
                .await
        }
        "concede" => client.command(json!({"type":"concede"})).await,
        "loseInfluence" => {
            let idx = hint["cardIndexes"][0].as_u64().unwrap();
            client
                .command(json!({"type":"loseInfluence","cardIndex": idx}))
                .await
        }
        "exchangeKeep" => {
            let keep: Vec<u64> = (0..hint["keepCount"].as_u64().unwrap()).collect();
            client
                .command(json!({"type":"exchange","keep": keep}))
                .await
        }
        other => panic!("unknown hint {other}"),
    }
}

fn choose_hint(hints: &[Value]) -> Option<Value> {
    let prefer = [
        "loseInfluence",
        "exchangeKeep",
        "prove",
        "concede",
        "pass",
        "coup",
        "income",
        "tax",
        "foreignAid",
        "steal",
        "assassinate",
        "exchange",
        "challenge",
        "block",
    ];
    for kind in prefer {
        if let Some(h) = hints.iter().find(|h| h["kind"] == kind) {
            return Some(h.clone());
        }
    }
    hints.first().cloned()
}

async fn refresh_all(clients: &mut [Client]) {
    for c in clients {
        while let Ok(Some(Ok(Message::Text(text)))) =
            tokio::time::timeout(Duration::from_millis(20), c.ws.next()).await
        {
            let value: Value = serde_json::from_str(&text).unwrap();
            c.frames.push(value.clone());
            if value["type"] == "snapshot" {
                c.last = Some(value["view"].clone());
            }
        }
    }
}

async fn play_until_winner(clients: &mut [Client], timeout: Duration) {
    let start = Instant::now();
    while start.elapsed() < timeout {
        refresh_all(clients).await;
        if clients
            .iter()
            .any(|c| c.last.as_ref().and_then(|v| v["winner"].as_str()).is_some())
        {
            return;
        }
        let mut acted = false;
        for c in clients.iter_mut() {
            let Some(view) = c.last.clone() else { continue };
            let hints = legal(&view);
            if let Some(hint) = choose_hint(&hints) {
                let reply = play_hint(c, &hint).await;
                if reply["type"] == "ack" {
                    acted = true;
                }
            }
        }
        if !acted {
            tokio::time::sleep(Duration::from_millis(15)).await;
        }
    }
    panic!("game did not finish");
}

fn assert_no_leaks(client: &Client, all_hidden: &[Vec<String>]) {
    for frame in &client.frames {
        if frame["type"] != "snapshot" {
            continue;
        }
        let text = frame.to_string();
        assert!(!text.contains("\"token\""), "token leaked: {text}");
        let view = &frame["view"];
        let you = view["you"].as_str().unwrap();
        let idx = you.trim_start_matches('p').parse::<usize>().unwrap();
        if let Some(game) = view.get("game").filter(|g| !g.is_null()) {
            for (i, hidden) in all_hidden.iter().enumerate() {
                if i == idx {
                    continue;
                }
                let public = &game["players"][i];
                assert!(public.get("cards").is_none());
                let _ = hidden;
            }
            if game["phase"]["kind"] != "awaitExchange" || game["phase"]["actor"] != you {
                assert!(game["private"]["exchangePool"].is_null());
            }
        }
    }
}

#[tokio::test]
async fn static_assets_and_invite_links() {
    let addr = boot().await;
    let body = reqwest_get(&format!("http://{addr}/")).await;
    assert!(body.contains("Coup"));
    let js = reqwest_get(&format!("http://{addr}/app.js")).await;
    assert!(js.contains("reconnect"));
    let invite = reqwest_get(&format!("http://{addr}/r/ABCD")).await;
    assert!(invite.contains("Coup"));
    let health = reqwest_get(&format!("http://{addr}/health")).await;
    assert!(health.contains("ok"));
}

async fn reqwest_get(url: &str) -> String {
    let stream = TcpStream::connect(url.trim_start_matches("http://").split('/').next().unwrap())
        .await
        .unwrap();
    let path = url
        .splitn(4, '/')
        .nth(3)
        .map(|p| format!("/{p}"))
        .unwrap_or("/".into());
    let req = format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut stream = stream;
    stream.write_all(req.as_bytes()).await.unwrap();
    let mut buf = Vec::new();
    stream.read_to_end(&mut buf).await.unwrap();
    String::from_utf8_lossy(&buf).to_string()
}

#[tokio::test]
async fn spoof_and_malformed_rejected() {
    let addr = boot().await;
    let mut c = Client::connect(addr).await;
    c.send_raw("{nope").await;
    let err = c.wait_type("error").await;
    assert_eq!(err["code"], "bad_json");

    c.send(json!({"type":"start","commandId":"x"})).await;
    let err = c.wait_type("error").await;
    assert_eq!(err["code"], "handshake_required");

    c.send(json!({"type":"create","name":"Ada","commandId":"c1","playerId":"p9"}))
        .await;
    let err = c.wait_type("error").await;
    assert_eq!(err["code"], "bad_json");

    c.handshake(json!({"type":"create","name":"Ada"})).await;
    let mut d = Client::connect(addr).await;
    d.handshake(json!({"type":"join","code": c.code, "name":"Bea"}))
        .await;
    c.drain().await;
    c.command(json!({"type":"start"})).await;
    d.drain().await;
    c.drain().await;

    let reply = d
        .command(json!({"type":"act","action":{"kind":"income"}}))
        .await;
    assert_eq!(reply["type"], "error");
    assert_eq!(reply["code"], "not_your_turn");

    let mut ghost = Client::connect(addr).await;
    ghost
        .send(json!({"type":"reconnect","code": c.code, "token":"deadbeef","commandId":"r1"}))
        .await;
    let err = ghost.wait_type("error").await;
    assert_eq!(err["code"], "bad_token");
}

#[tokio::test]
async fn command_id_is_idempotent() {
    let addr = boot().await;
    let mut clients = table(addr, 2).await;
    clients[0]
        .send(json!({"type":"act","action":{"kind":"income"},"commandId":"same"}))
        .await;
    let first = clients[0].wait_type("ack").await;
    assert_eq!(first["commandId"], "same");
    clients[0].drain().await;
    let coins = clients[0].view()["game"]["players"][0]["coins"]
        .as_u64()
        .unwrap();
    clients[0]
        .send(json!({"type":"act","action":{"kind":"income"},"commandId":"same"}))
        .await;
    let replay = clients[0].wait_type("ack").await;
    assert_eq!(replay["commandId"], "same");
    clients[0].drain().await;
    assert_eq!(
        clients[0].view()["game"]["players"][0]["coins"]
            .as_u64()
            .unwrap(),
        coins
    );
}

#[tokio::test]
async fn race_first_challenge_wins() {
    let addr = boot().await;
    let mut clients = table(addr, 3).await;
    let tax = clients[0]
        .command(json!({"type":"act","action":{"kind":"tax"}}))
        .await;
    assert_eq!(tax["type"], "ack");
    for c in &mut clients {
        c.drain().await;
    }
    clients[1]
        .send(json!({"type":"challenge","commandId":"r1"}))
        .await;
    clients[2]
        .send(json!({"type":"challenge","commandId":"r2"}))
        .await;
    let a = loop {
        let msg = clients[1].recv().await;
        if msg["type"] == "ack" || msg["type"] == "error" {
            break msg;
        }
    };
    let b = loop {
        let msg = clients[2].recv().await;
        if msg["type"] == "ack" || msg["type"] == "error" {
            break msg;
        }
    };
    let wins = [&a, &b].iter().filter(|m| m["type"] == "ack").count();
    let losses = [&a, &b].iter().filter(|m| m["type"] == "error").count();
    assert_eq!(wins, 1, "{a} {b}");
    assert_eq!(losses, 1, "{a} {b}");
    clients[0].drain().await;
    assert_eq!(clients[0].view()["game"]["phase"]["kind"], "awaitProve");
}

#[tokio::test]
async fn hidden_cards_never_leak() {
    let addr = boot().await;
    let mut clients = table(addr, 3).await;
    play_n_turns(&mut clients, 8).await;
    for viewer in &clients {
        let you = viewer.view()["you"].as_str().unwrap().to_string();
        let own: Vec<String> = viewer.view()["game"]["private"]["cards"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect();
        let revealed: Vec<String> = viewer.view()["game"]["players"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|p| {
                p["revealed"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_str().unwrap().to_string())
            })
            .collect();
        for other in &clients {
            if other.player_id == you {
                continue;
            }
            for role in other.view()["game"]["private"]["cards"].as_array().unwrap() {
                let role = role.as_str().unwrap();
                if own.iter().any(|r| r == role) || revealed.iter().any(|r| r == role) {
                    continue;
                }
                for frame in &viewer.frames {
                    if frame["type"] != "snapshot" {
                        continue;
                    }
                    let private = &frame["view"]["game"]["private"];
                    if private.is_null() {
                        continue;
                    }
                    let cards = private["cards"].to_string();
                    assert!(
                        !cards.contains(&format!("\"{role}\"")),
                        "{} saw hidden {role} from {}",
                        you,
                        other.player_id
                    );
                }
            }
        }
        assert_no_leaks(
            viewer,
            &clients
                .iter()
                .map(|c| {
                    c.view()["game"]["private"]["cards"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|v| v.as_str().unwrap().to_string())
                        .collect()
                })
                .collect::<Vec<_>>(),
        );
    }
}

async fn play_n_turns(clients: &mut [Client], n: usize) {
    for _ in 0..n {
        refresh_all(clients).await;
        for c in clients.iter_mut() {
            let Some(view) = c.last.clone() else { continue };
            if let Some(hint) = choose_hint(&legal(&view)) {
                let _ = play_hint(c, &hint).await;
            }
        }
    }
}

#[tokio::test]
async fn reconnect_restores_private_cards_mid_phase() {
    let addr = boot().await;
    let mut clients = table(addr, 2).await;
    let cards = clients[0].view()["game"]["private"]["cards"].clone();
    let token = clients[0].token.clone();
    let code = clients[0].code.clone();
    clients[0].ws.close(None).await.ok();
    tokio::time::sleep(Duration::from_millis(50)).await;
    let mut back = Client::connect(addr).await;
    back.handshake(json!({"type":"reconnect","code": code, "token": token}))
        .await;
    clients[1].drain().await;
    assert_eq!(back.view()["game"]["private"]["cards"], cards);
    assert_eq!(back.view()["game"]["phase"]["kind"], "awaitAction");
}

#[tokio::test]
async fn host_transfers_on_disconnect() {
    let addr = boot().await;
    let mut host = Client::connect(addr).await;
    host.handshake(json!({"type":"create","name":"Host"})).await;
    let mut guest = Client::connect(addr).await;
    guest
        .handshake(json!({"type":"join","code": host.code, "name":"Guest"}))
        .await;
    host.ws.close(None).await.ok();
    tokio::time::sleep(Duration::from_millis(80)).await;
    guest.drain().await;
    guest.wait_snapshot().await;
    assert_eq!(guest.view()["hostId"], guest.player_id);
}

#[tokio::test]
async fn bots_and_rematch() {
    let addr = boot().await;
    let mut host = Client::connect(addr).await;
    host.handshake(json!({"type":"create","name":"Host"})).await;
    let ack = host.command(json!({"type":"addBot"})).await;
    assert_eq!(ack["type"], "ack");
    host.drain().await;
    assert_eq!(host.view()["seats"].as_array().unwrap().len(), 2);
    let ack = host.command(json!({"type":"start"})).await;
    assert_eq!(ack["type"], "ack");
    host.drain().await;
    let mut clients = vec![host];
    play_until_winner(&mut clients, Duration::from_secs(20)).await;
    let rematch = clients[0].command(json!({"type":"rematch"})).await;
    assert_eq!(rematch["type"], "ack", "{rematch}");
    clients[0].drain().await;
    assert_eq!(clients[0].view()["game"]["phase"]["kind"], "awaitAction");
}

#[tokio::test]
async fn stall_auto_passes() {
    let (addr, _) = spawn_test_server(ServerConfig {
        stall: Duration::from_millis(180),
        bot_delay: Duration::ZERO,
    })
    .await;
    let mut clients = table(addr, 2).await;
    let before = clients[0].view()["game"]["players"][0]["coins"]
        .as_u64()
        .unwrap();
    tokio::time::sleep(Duration::from_millis(400)).await;
    clients[0].drain().await;
    clients[0].wait_snapshot().await;
    let after = clients[0].view()["game"]["players"][0]["coins"]
        .as_u64()
        .unwrap();
    let phase = clients[0].view()["game"]["phase"]["kind"].as_str().unwrap();
    assert!(
        after > before
            || phase != "awaitAction"
            || clients[0].view()["game"]["phase"]["actor"] != "p0"
    );
}

#[tokio::test]
async fn full_games_two_to_six() {
    let addr = boot().await;
    for n in 2..=6 {
        let mut clients = table(addr, n).await;
        play_until_winner(&mut clients, Duration::from_secs(25)).await;
        assert!(clients[0].view()["winner"].as_str().is_some());
    }
}

#[tokio::test]
async fn latency_income_round_trip() {
    let addr = boot().await;
    let mut samples = Vec::new();
    for _ in 0..5 {
        let mut clients = table(addr, 2).await;
        for i in 0..8 {
            refresh_all(&mut clients).await;
            let actor = if clients[0].view()["game"]["phase"]["actor"] == clients[0].player_id {
                0
            } else {
                1
            };
            let id = format!("lat{i}");
            let t0 = Instant::now();
            clients[actor]
                .send(json!({"type":"act","action":{"kind":"income"},"commandId": id}))
                .await;
            let reply = loop {
                let msg = clients[actor].recv().await;
                if msg["type"] == "ack" || msg["type"] == "error" {
                    break msg;
                }
            };
            let dt = t0.elapsed();
            assert_eq!(reply["type"], "ack", "{reply}");
            clients[0].drain().await;
            clients[1].drain().await;
            samples.push(dt);
            let _ = i;
        }
    }
    samples.sort();
    let p50 = samples[samples.len() / 2];
    let p99 = samples[(samples.len() * 99) / 100];
    eprintln!(
        "latency income rtt n={} p50={:?} p99={:?} min={:?} max={:?}",
        samples.len(),
        p50,
        p99,
        samples[0],
        samples[samples.len() - 1]
    );
    assert!(p99 < Duration::from_millis(250), "p99 {p99:?}");
}
