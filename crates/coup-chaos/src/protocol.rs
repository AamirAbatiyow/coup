use serde::{Deserialize, Serialize};

use crate::engine::{Command, PlayerView, Role};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ClientMsg {
    Hello {
        name: String,
        room: String,
        #[serde(default)]
        players: Option<u8>,
        #[serde(default)]
        session: Option<String>,
    },
    Reconnect {
        session: String,
    },
    Cmd {
        #[serde(rename = "commandId")]
        command_id: String,
        cmd: Command,
    },
    Sync,
    Ping,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ServerMsg {
    Welcome {
        session: String,
        #[serde(rename = "playerId")]
        player_id: u8,
        room: String,
    },
    Snapshot {
        seq: u64,
        view: PlayerView,
    },
    Ack {
        #[serde(rename = "commandId")]
        command_id: String,
        ok: bool,
        #[serde(default)]
        error: Option<String>,
    },
    Error {
        message: String,
    },
    Pong,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicPlayer {
    pub id: u8,
    pub name: String,
    pub coins: u8,
    pub hidden_count: u8,
    pub revealed: Vec<Role>,
    pub alive: bool,
    pub connected: bool,
}

pub fn encode_client(msg: &ClientMsg) -> String {
    serde_json::to_string(msg).expect("client msg serializes")
}

pub fn encode_server(msg: &ServerMsg) -> String {
    serde_json::to_string(msg).expect("server msg serializes")
}

pub fn decode_client(text: &str) -> Result<ClientMsg, String> {
    serde_json::from_str(text).map_err(|e| e.to_string())
}

pub fn decode_server(text: &str) -> Result<ServerMsg, String> {
    serde_json::from_str(text).map_err(|e| e.to_string())
}
