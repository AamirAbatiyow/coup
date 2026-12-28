use futures_util::{SinkExt, StreamExt};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tokio_tungstenite::{connect_async, tungstenite::Message, MaybeTlsStream, WebSocketStream};

use crate::bot::choose_bot_command;
use crate::engine::{apply, create_game, Command, Game, Phase, SeedRng};
use crate::protocol::{
    encode_client, parse_server_message, ClientMessage, RoomTicket, SeatRole, ServerMessage,
    TableSnapshot,
};
use crate::view::{project, SeatInfo};

pub struct LocalTable {
    pub room_code: String,
    pub host_id: String,
    pub seats: Vec<SeatInfo>,
    pub game: Option<Game>,
    pub log: Vec<String>,
    pub rng: SeedRng,
    pub viewer_id: String,
    bot_seq: u64,
}

impl LocalTable {
    pub fn offline(name: &str, bots: usize, seed: u64) -> Result<Self, String> {
        if bots == 0 || bots > 5 {
            return Err("offline tables need 1 to 5 bots".into());
        }
        let viewer_id = "p0".to_string();
        let mut seats = vec![SeatInfo {
            id: viewer_id.clone(),
            name: name.to_string(),
            connected: true,
            bot: false,
        }];
        for index in 1..=bots {
            seats.push(SeatInfo {
                id: format!("bot{index}"),
                name: format!("Bot {index}"),
                connected: true,
                bot: true,
            });
        }
        let mut table = Self {
            room_code: "SOLO".to_string(),
            host_id: viewer_id.clone(),
            seats,
            game: None,
            log: vec!["Offline table ready.".to_string()],
            rng: SeedRng::new(seed),
            viewer_id,
            bot_seq: 1,
        };
        table.start()?;
        table.run_bots();
        Ok(table)
    }

    pub fn start(&mut self) -> Result<(), String> {
        let ids: Vec<String> = self.seats.iter().map(|seat| seat.id.clone()).collect();
        let game = create_game(&ids, &mut self.rng).map_err(|error| error.message)?;
        self.log.push("The coup begins.".to_string());
        self.game = Some(game);
        Ok(())
    }

    pub fn snapshot(&self) -> TableSnapshot {
        project(crate::view::ViewRequest {
            room_code: &self.room_code,
            host_id: &self.host_id,
            started: self.game.is_some(),
            seats: &self.seats,
            game: self.game.as_ref(),
            log: &self.log,
            viewer_id: Some(&self.viewer_id),
            role: SeatRole::Player,
        })
    }

    pub fn apply_human(&mut self, command: Command) -> Result<(), String> {
        let game = self
            .game
            .as_ref()
            .ok_or_else(|| "game has not started".to_string())?;
        let next =
            apply(game, &self.viewer_id, &command, &mut self.rng).map_err(|error| error.message)?;
        self.log
            .push(narrate(&self.seats, &self.viewer_id, &command));
        self.game = Some(next);
        self.run_bots();
        Ok(())
    }

    fn run_bots(&mut self) {
        for _ in 0..400 {
            let Some(game) = self.game.as_ref() else {
                return;
            };
            if matches!(game.phase, Phase::GameOver { .. }) {
                if let Phase::GameOver { winner } = &game.phase {
                    let name = seat_name(&self.seats, winner);
                    if self.log.last().map(|line| line.as_str()) != Some(&format!("{name} wins.")) {
                        self.log.push(format!("{name} wins."));
                    }
                }
                return;
            }
            let waiting = crate::engine::waiting_on(game);
            let bot_id = waiting
                .into_iter()
                .find(|id| self.seats.iter().any(|seat| seat.id == *id && seat.bot));
            let Some(bot_id) = bot_id else {
                return;
            };
            self.bot_seq += 1;
            let Some(command) = choose_bot_command(game, &bot_id, self.bot_seq.wrapping_mul(17))
            else {
                return;
            };
            match apply(game, &bot_id, &command, &mut self.rng) {
                Ok(next) => {
                    self.log.push(narrate(&self.seats, &bot_id, &command));
                    self.game = Some(next);
                }
                Err(_) => return,
            }
        }
    }
}

fn seat_name(seats: &[SeatInfo], id: &str) -> String {
    seats
        .iter()
        .find(|seat| seat.id == id)
        .map(|seat| seat.name.clone())
        .unwrap_or_else(|| id.to_string())
}

pub fn narrate(seats: &[SeatInfo], actor: &str, command: &Command) -> String {
    let name = seat_name(seats, actor);
    match command {
        Command::Income => format!("{name} takes Income."),
        Command::ForeignAid => format!("{name} takes Foreign Aid."),
        Command::Tax => format!("{name} claims Duke and takes Tax."),
        Command::Exchange => format!("{name} claims Ambassador and exchanges."),
        Command::Coup { target } => format!("{name} coups {}.", seat_name(seats, target)),
        Command::Assassinate { target } => {
            format!(
                "{name} claims Assassin against {}.",
                seat_name(seats, target)
            )
        }
        Command::Steal { target } => {
            format!(
                "{name} claims Captain and steals from {}.",
                seat_name(seats, target)
            )
        }
        Command::Challenge => format!("{name} challenges."),
        Command::Pass => format!("{name} passes."),
        Command::Block { role } => format!("{name} claims {} to block.", role.name()),
        Command::Prove { .. } => format!("{name} proves the claim."),
        Command::Concede => format!("{name} concedes the challenge."),
        Command::Reveal { .. } => format!("{name} reveals an influence."),
        Command::ReturnCards { .. } => format!("{name} returns two cards."),
    }
}

pub struct OnlineClient {
    pub http_base: String,
    pub ws_url: String,
    sink: Option<
        futures_util::stream::SplitSink<WebSocketStream<MaybeTlsStream<TcpStream>>, Message>,
    >,
    inbound: Option<mpsc::UnboundedReceiver<Result<ServerMessage, String>>>,
}

impl OnlineClient {
    pub fn new(http_base: String, ws_url: String) -> Self {
        Self {
            http_base,
            ws_url,
            sink: None,
            inbound: None,
        }
    }

    pub async fn create_room(&self, name: &str) -> Result<RoomTicket, String> {
        post_json(
            &format!("{}/api/rooms", self.http_base.trim_end_matches('/')),
            &serde_json::json!({ "name": name }),
        )
        .await
    }

    pub async fn join_room(&self, code: &str, name: &str) -> Result<RoomTicket, String> {
        post_json(
            &format!(
                "{}/api/rooms/{}/join",
                self.http_base.trim_end_matches('/'),
                code
            ),
            &serde_json::json!({ "name": name }),
        )
        .await
    }

    pub async fn connect(&mut self, ticket: &RoomTicket) -> Result<Vec<ServerMessage>, String> {
        let (socket, _) = connect_async(&self.ws_url)
            .await
            .map_err(|error| error.to_string())?;
        let (sink, mut source) = socket.split();
        self.sink = Some(sink);
        let (tx, rx) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            while let Some(frame) = source.next().await {
                let parsed = match frame {
                    Ok(Message::Text(text)) => parse_server_message(&text),
                    Ok(Message::Close(_)) | Err(_) => Err("server closed the socket".into()),
                    Ok(_) => continue,
                };
                let closed = parsed.is_err();
                if tx.send(parsed).is_err() || closed {
                    break;
                }
            }
        });
        self.inbound = Some(rx);
        self.send(&ClientMessage::Hello {
            session_token: ticket.session_token.clone(),
        })
        .await?;
        let mut inbound = Vec::new();
        for _ in 0..8 {
            match self.recv().await {
                Ok(message) => {
                    let done = matches!(message, ServerMessage::Snapshot { .. });
                    inbound.push(message);
                    if done {
                        break;
                    }
                }
                Err(error) => return Err(error),
            }
        }
        Ok(inbound)
    }

    pub async fn send(&mut self, message: &ClientMessage) -> Result<(), String> {
        let sink = self
            .sink
            .as_mut()
            .ok_or_else(|| "socket is closed".to_string())?;
        sink.send(Message::Text(encode_client(message).into()))
            .await
            .map_err(|error| error.to_string())
    }

    pub async fn recv(&mut self) -> Result<ServerMessage, String> {
        let inbound = self
            .inbound
            .as_mut()
            .ok_or_else(|| "socket is closed".to_string())?;
        inbound
            .recv()
            .await
            .unwrap_or_else(|| Err("server closed the socket".into()))
    }
}

async fn post_json(url: &str, body: &serde_json::Value) -> Result<RoomTicket, String> {
    let parsed = parse_http_url(url)?;
    let mut stream = TcpStream::connect((parsed.host.as_str(), parsed.port))
        .await
        .map_err(|error| error.to_string())?;
    let payload = body.to_string();
    let request = format!(
        "POST {} HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        parsed.path,
        parsed.host,
        payload.len(),
        payload
    );
    stream
        .write_all(request.as_bytes())
        .await
        .map_err(|error| error.to_string())?;
    let mut raw = Vec::new();
    stream
        .read_to_end(&mut raw)
        .await
        .map_err(|error| error.to_string())?;
    let text = String::from_utf8_lossy(&raw);
    let (head, body) = text
        .split_once("\r\n\r\n")
        .ok_or_else(|| "malformed HTTP response".to_string())?;
    let status = head
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .unwrap_or("0");
    if status != "201" && status != "200" {
        return Err(body.trim().to_string());
    }
    serde_json::from_str(body.trim()).map_err(|error| error.to_string())
}

struct HttpUrl {
    host: String,
    port: u16,
    path: String,
}

fn parse_http_url(url: &str) -> Result<HttpUrl, String> {
    let rest = url
        .strip_prefix("http://")
        .ok_or_else(|| "only http:// bases are supported".to_string())?;
    let (hostport, path) = rest.split_once('/').unwrap_or((rest, ""));
    let path = format!("/{path}");
    let (host, port) = if let Some((host, port)) = hostport.split_once(':') {
        (
            host.to_string(),
            port.parse::<u16>().map_err(|error| error.to_string())?,
        )
    } else {
        (hostport.to_string(), 80)
    };
    Ok(HttpUrl { host, port, path })
}

pub fn command_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

pub fn derive_endpoints(url: &str) -> Result<(String, String), String> {
    if let Some(rest) = url.strip_prefix("ws://") {
        let host = rest.split('/').next().unwrap_or(rest);
        let http = format!("http://{host}");
        let ws = if url.contains("/ws") {
            url.to_string()
        } else {
            format!("ws://{host}/ws")
        };
        return Ok((http, ws));
    }
    if let Some(rest) = url.strip_prefix("http://") {
        let host = rest.split('/').next().unwrap_or(rest);
        return Ok((format!("http://{host}"), format!("ws://{host}/ws")));
    }
    Err("url must start with ws:// or http://".into())
}
