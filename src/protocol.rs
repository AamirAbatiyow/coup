use crate::engine::{Command, View};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ClientMsg {
    Create {
        name: String,
    },
    Join {
        code: String,
        name: String,
    },
    Reconnect {
        token: String,
    },
    Start,
    AddBot,
    Rematch,
    #[serde(rename_all = "camelCase")]
    Play {
        command_id: String,
        command: Command,
    },
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ServerMsg {
    Welcome {
        token: String,
        code: String,
        seat: Option<usize>,
        host: bool,
    },
    Lobby {
        lobby: LobbyView,
    },
    State {
        view: Box<View>,
        lobby: LobbyView,
    },
    Error {
        message: String,
    },
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LobbyView {
    pub code: String,
    pub host_seat: Option<usize>,
    pub started: bool,
    pub seats: Vec<SeatView>,
    pub invite_path: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeatView {
    pub name: String,
    pub bot: bool,
    pub connected: bool,
}
