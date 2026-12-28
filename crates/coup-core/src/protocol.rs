use serde::{Deserialize, Serialize};

use crate::engine::Command;
use crate::view::PlayerView;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClientMsg {
    Create {
        name: String,
        room: String,
        seats: u8,
        seed: u64,
    },
    Join {
        name: String,
        room: String,
    },
    Start,
    Cmd {
        cmd: Command,
    },
    Ping {
        nonce: u64,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServerMsg {
    Hello {
        player: u8,
        room: String,
        seats: u8,
    },
    Lobby {
        room: String,
        seated: u8,
        seats: u8,
        started: bool,
    },
    State {
        view: PlayerView,
    },
    Pong {
        nonce: u64,
    },
    Err {
        msg: String,
    },
}
