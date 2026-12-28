use serde::{Deserialize, Serialize};

use crate::engine::{Command, Role};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicCard {
    pub id: String,
    pub role: Role,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotPlayer {
    pub id: String,
    pub name: String,
    pub coins: u32,
    pub influence_count: usize,
    pub revealed: Vec<PublicCard>,
    pub alive: bool,
    pub connected: bool,
    pub host: bool,
    pub bot: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct YouView {
    pub id: String,
    pub role: SeatRole,
    pub cards: Vec<PublicCard>,
    pub exchange_drawn: Option<Vec<PublicCard>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SeatRole {
    Player,
    Spectator,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TableSnapshot {
    pub room_code: String,
    pub join_path: String,
    pub host_id: String,
    pub started: bool,
    pub phase_kind: String,
    pub phase_label: String,
    pub you: Option<YouView>,
    pub players: Vec<SnapshotPlayer>,
    pub actor_id: Option<String>,
    pub waiting_on: Vec<String>,
    pub influence_loss_player_id: Option<String>,
    pub exchange_player_id: Option<String>,
    pub prove_claimant_id: Option<String>,
    pub winner_id: Option<String>,
    pub treasury: u32,
    pub turn: u32,
    pub log: Vec<String>,
    pub legal: Vec<Command>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ClientMessage {
    Hello {
        #[serde(rename = "sessionToken")]
        session_token: String,
    },
    Command {
        #[serde(rename = "commandId")]
        command_id: String,
        command: Command,
    },
    Start,
    Rematch,
    AddBot,
    RemoveBot {
        #[serde(rename = "botId")]
        bot_id: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ServerMessage {
    Welcome {
        #[serde(rename = "playerId")]
        player_id: String,
        #[serde(rename = "roomCode")]
        room_code: String,
        role: SeatRole,
        #[serde(rename = "joinPath")]
        join_path: String,
    },
    Snapshot {
        snapshot: Box<TableSnapshot>,
    },
    Error {
        code: String,
        message: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomTicket {
    pub room_code: String,
    pub player_id: String,
    pub session_token: String,
    pub join_path: String,
    #[serde(default)]
    pub role: Option<SeatRole>,
}

pub fn parse_server_message(raw: &str) -> Result<ServerMessage, String> {
    serde_json::from_str(raw).map_err(|error| error.to_string())
}

pub fn parse_client_message(raw: &str) -> Result<ClientMessage, String> {
    serde_json::from_str(raw).map_err(|error| error.to_string())
}

pub fn encode_client(message: &ClientMessage) -> String {
    serde_json::to_string(message).expect("client messages serialize")
}

pub fn encode_server(message: &ServerMessage) -> String {
    serde_json::to_string(message).expect("server messages serialize")
}

pub fn valid_name(name: &str) -> bool {
    let trimmed = name.trim();
    !trimmed.is_empty()
        && trimmed.len() <= 24
        && trimmed.bytes().all(|byte| {
            byte.is_ascii_alphanumeric() || byte == b' ' || byte == b'_' || byte == b'-'
        })
}

pub fn valid_room_code(code: &str) -> bool {
    let code = code.trim();
    code.len() == 4 && code.bytes().all(|byte| byte.is_ascii_alphabetic())
}

pub fn normalize_room_code(code: &str) -> String {
    code.trim().to_ascii_uppercase()
}
