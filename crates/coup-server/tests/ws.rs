use coup_server::{start_server, ServerOptions};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::Duration;
use tokio::time::{sleep, timeout};
use tokio_tungstenite::{connect_async, tungstenite::Message};

struct Client {
    name: String,
    player_id: String,
    session: String,
    room: String,
    snapshot: Option<Value>,
    errors: Vec<Value>,
    frames: Vec<Value>,
    write: Option<futures_util::stream::SplitSink<
        tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>,
        Message,
    >>,
    read_task: Option<tokio::task::JoinHandle<()>>,
    inbox: std::sync::Arc<tokio::sync::Mutex<Vec<Value>>>,
}

impl Client {
    fn new(name: &str) -> Self {
        Self {
            name: name.into(),
            player_id: String::new(),
            session: String::new(),
            room: String::new(),
            snapshot: None,
            errors: Vec::new(),
            frames: Vec::new(),
            write: None,
            read_task: None,
            inbox: std::sync::Arc::new(tokio::sync::Mutex::new(Vec::new())),
        }
    }

    async fn create(&mut self, base: &str) {
        let data = post(base, "/api/rooms", json!({"name": self.name})).await;
        self.absorb(&data);
        self.connect(base).await;
    }

    async fn join(&mut self, base: &str, room: &str) {
        let data = post(base, &format!("/api/rooms/{room}/join"), json!({"name": self.name})).await;
        self.absorb(&data);
        self.connect(base).await;
    }

    fn absorb(&mut self, data: &Value) {
        self.player_id = data["playerId"].as_str().unwrap_or("").into();
        self.session = data["sessionToken"].as_str().unwrap_or("").into();
        self.room = data["roomCode"].as_str().unwrap_or("").into();
    }

    async fn connect(&mut self, base: &str) {
        let url = format!("{}/ws", base.replace("http", "ws"));
        let (ws, _) = connect_async(url).await.expect("ws");
        let (write, mut read) = ws.split();
        self.write = Some(write);
        let inbox = self.inbox.clone();
        self.read_task = Some(tokio::spawn(async move {
            while let Some(Ok(Message::Text(text))) = read.next().await {
                if let Ok(value) = serde_json::from_str::<Value>(&text) {
                    inbox.lock().await.push(value);
                }
            }
        }));
        self.send(json!({"type":"hello","sessionToken": self.session})).await;
        self.wait_snapshot().await;
    }

    async fn send(&mut self, payload: Value) {
        if let Some(write) = self.write.as_mut() {
            write
                .send(Message::Text(payload.to_string()))
                .await
                .expect("send");
        }
    }

    async fn command(&mut self, command: Value) {
        self.command_with(command, None, None).await;
    }

    async fn command_with(&mut self, command: Value, turn_id: Option<u64>, window_id: Option<u64>) {
        let mut payload = json!({
            "type":"command",
            "commandId": format!("cmd-{}", uuid_like()),
            "command": command
        });
        if let Some(turn_id) = turn_id {
            payload["turnId"] = json!(turn_id);
        }
        if let Some(window_id) = window_id {
            payload["windowId"] = json!(window_id);
        }
        self.send(payload).await;
    }

    async fn pump(&mut self) {
        let mut inbox = self.inbox.lock().await;
        for frame in inbox.drain(..) {
            if frame["type"] == "error" {
                self.errors.push(frame.clone());
            }
            if frame["type"] == "welcome" {
                if let Some(id) = frame["playerId"].as_str() {
                    self.player_id = id.into();
                }
            }
            if frame["type"] == "snapshot" {
                self.snapshot = Some(frame["snapshot"].clone());
            }
            self.frames.push(frame);
        }
    }

    async fn wait_snapshot(&mut self) {
        timeout(Duration::from_secs(4), async {
            loop {
                self.pump().await;
                if self.snapshot.is_some() {
                    return;
                }
                sleep(Duration::from_millis(15)).await;
            }
        })
        .await
        .expect("snapshot");
    }

    async fn wait_for<F: Fn(&Client) -> bool>(&mut self, pred: F, label: &str) {
        timeout(Duration::from_secs(6), async {
            loop {
                self.pump().await;
                if pred(self) {
                    return;
                }
                sleep(Duration::from_millis(15)).await;
            }
        })
        .await
        .unwrap_or_else(|_| panic!("{} timed out waiting for {label}", self.name));
    }
}

fn uuid_like() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    format!(
        "{:x}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    )
}

async fn post(base: &str, path: &str, body: Value) -> Value {
    let client = reqwest::Client::new();
    let response = client
        .post(format!("{base}{path}"))
        .json(&body)
        .send()
        .await
        .expect("http");
    assert!(response.status().is_success(), "{}", response.status());
    response.json().await.unwrap()
}

async fn boot() -> (coup_server::RunningServer, String) {
    let public = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../public");
    let server = start_server(ServerOptions {
        host: "127.0.0.1".into(),
        port: 0,
        seed: Some(11),
        response_timeout_ms: 120_000,
        bot_delay_ms: 15,
        public_dir: public,
        drain_timeout_ms: 200,
    })
    .await
    .expect("server");
    let base = format!("http://127.0.0.1:{}", server.port);
    (server, base)
}

fn coins(client: &Client) -> i64 {
    client.snapshot.as_ref().unwrap()["players"]
        .as_array()
        .unwrap()
        .iter()
        .find(|player| player["id"] == client.player_id)
        .unwrap()["coins"]
        .as_i64()
        .unwrap()
}

fn phase(client: &Client) -> String {
    client.snapshot.as_ref().unwrap()["phaseKind"]
        .as_str()
        .unwrap()
        .into()
}

#[tokio::test]
async fn health_metrics_and_static_contract() {
    let (server, base) = boot().await;
    let health: Value = reqwest::get(format!("{base}/healthz"))
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(health["ok"], true);
    let metrics = reqwest::get(format!("{base}/metrics"))
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(metrics.contains("coup_rooms"));
    server.close().await;
}

#[tokio::test]
async fn two_player_income_and_hidden_cards() {
    let (server, base) = boot().await;
    let mut host = Client::new("Ada");
    let mut guest = Client::new("Bea");
    host.create(&base).await;
    guest.join(&base, &host.room).await;
    host.send(json!({"type":"start"})).await;
    host.wait_for(|c| phase(c) == "awaitAction", "start").await;
    guest.wait_for(|c| c.snapshot.as_ref().unwrap()["started"] == true, "guest start")
        .await;

    let host_cards = host.snapshot.as_ref().unwrap()["you"]["cards"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(host_cards.len(), 2);
    let guest_raw = serde_json::to_string(&guest.frames).unwrap();
    for card in &host_cards {
        let id = card["id"].as_str().unwrap();
        assert!(
            !guest_raw.contains(&format!("\"{id}\"")),
            "guest saw host card {id}"
        );
    }

    let actor_is_host = host.snapshot.as_ref().unwrap()["legal"]
        .as_array()
        .unwrap()
        .iter()
        .any(|command| command["kind"] == "income");
    let before = if actor_is_host { coins(&host) } else { coins(&guest) };
    if actor_is_host {
        host.command(json!({"kind":"income"})).await;
        host.wait_for(|c| coins(c) == before + 1, "income").await;
    } else {
        guest.command(json!({"kind":"income"})).await;
        guest.wait_for(|c| coins(c) == before + 1, "income").await;
    }
    server.close().await;
}

#[tokio::test]
async fn stale_window_id_is_rejected() {
    let (server, base) = boot().await;
    let mut host = Client::new("Ada");
    let mut guest = Client::new("Bea");
    host.create(&base).await;
    guest.join(&base, &host.room).await;
    host.send(json!({"type":"start"})).await;
    host.wait_for(|c| phase(c) == "awaitAction", "start").await;
    guest.wait_for(|c| phase(c) == "awaitAction", "guest start")
        .await;

    let actor = if host.snapshot.as_ref().unwrap()["legal"]
        .as_array()
        .unwrap()
        .iter()
        .any(|command| command["kind"] == "income")
    {
        &mut host
    } else {
        &mut guest
    };
    let turn_id = actor.snapshot.as_ref().unwrap()["turnId"].as_u64().unwrap();
    let window_id = actor.snapshot.as_ref().unwrap()["windowId"].as_u64().unwrap();
    let before = coins(actor);
    actor
        .command_with(json!({"kind":"income"}), Some(turn_id), Some(window_id))
        .await;
    actor.wait_for(|c| coins(c) == before + 1, "bound income").await;

    actor
        .command_with(json!({"kind":"income"}), Some(turn_id), Some(window_id))
        .await;
    actor
        .wait_for(|c| c.errors.iter().any(|err| err["code"] == "stale_window"), "stale")
        .await;
    actor.pump().await;
    assert_eq!(coins(actor), before + 1);
    server.close().await;
}

#[tokio::test]
async fn omitted_window_id_still_works_for_old_clients() {
    let (server, base) = boot().await;
    let mut host = Client::new("Ada");
    let mut guest = Client::new("Bea");
    host.create(&base).await;
    guest.join(&base, &host.room).await;
    host.send(json!({"type":"start"})).await;
    host.wait_for(|c| phase(c) == "awaitAction", "start").await;
    let actor_is_host = host.snapshot.as_ref().unwrap()["legal"]
        .as_array()
        .unwrap()
        .iter()
        .any(|command| command["kind"] == "income");
    if actor_is_host {
        host.command(json!({"kind":"income"})).await;
        host.wait_for(|c| phase(c) == "awaitAction" && coins(c) >= 2, "legacy income")
            .await;
    } else {
        guest.wait_for(|c| phase(c) == "awaitAction", "guest").await;
        guest.command(json!({"kind":"income"})).await;
        guest
            .wait_for(|c| phase(c) == "awaitAction", "legacy income")
            .await;
    }
    server.close().await;
}

#[tokio::test]
async fn bot_game_reaches_winner() {
    let (server, base) = boot().await;
    let mut host = Client::new("Solo");
    host.create(&base).await;
    host.send(json!({"type":"addBot","difficulty":"tactical"})).await;
    host.wait_for(|c| {
        c.snapshot.as_ref().unwrap()["players"]
            .as_array()
            .unwrap()
            .len()
            == 2
    }, "bot seated")
    .await;
    host.send(json!({"type":"start"})).await;
    host.wait_for(|c| phase(c) == "awaitAction", "start").await;
    timeout(Duration::from_secs(25), async {
        loop {
            host.pump().await;
            if phase(&host) == "gameOver" {
                return;
            }
            let legal = host.snapshot.as_ref().unwrap()["legal"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            if let Some(command) = legal.iter().find(|command| {
                matches!(
                    command["kind"].as_str(),
                    Some("reveal" | "prove" | "concede" | "returnCards" | "income" | "pass" | "coup")
                )
            }) {
                host.command(command.clone()).await;
            }
            sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("bot game");
    assert!(host.snapshot.as_ref().unwrap()["winnerId"].is_string());
    server.close().await;
}

#[tokio::test]
async fn spoof_and_duplicate_command_are_safe() {
    let (server, base) = boot().await;
    let mut host = Client::new("Ada");
    let mut guest = Client::new("Bea");
    host.create(&base).await;
    guest.join(&base, &host.room).await;
    host.send(json!({"type":"start"})).await;
    host.wait_for(|c| phase(c) == "awaitAction", "start").await;
    guest.wait_for(|c| phase(c) == "awaitAction", "guest").await;
    guest
        .send(json!({
            "type":"command",
            "commandId":"spoof-command-1",
            "command":{"kind":"income"},
            "playerId": host.player_id
        }))
        .await;
    guest
        .wait_for(|c| c.errors.iter().any(|err| err["code"] == "spoofed_player"), "spoof")
        .await;

    let actor = if host.snapshot.as_ref().unwrap()["legal"]
        .as_array()
        .unwrap()
        .iter()
        .any(|command| command["kind"] == "income")
    {
        &mut host
    } else {
        &mut guest
    };
    let before = coins(actor);
    actor
        .send(json!({"type":"command","commandId":"idempotent-income","command":{"kind":"income"}}))
        .await;
    actor.wait_for(|c| coins(c) == before + 1, "first").await;
    actor
        .send(json!({"type":"command","commandId":"idempotent-income","command":{"kind":"income"}}))
        .await;
    sleep(Duration::from_millis(80)).await;
    actor.pump().await;
    assert_eq!(coins(actor), before + 1);
    server.close().await;
}
