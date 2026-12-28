use coup_engine::{Action, Command, PlayerId, Role};
use serde::{Deserialize, Serialize};

use crate::snapshot::RoomSnapshot;

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum ClientMsg {
    Create {
        name: String,
        #[serde(rename = "commandId")]
        command_id: String,
    },
    Join {
        code: String,
        name: String,
        #[serde(rename = "commandId")]
        command_id: String,
    },
    Reconnect {
        code: String,
        token: String,
        #[serde(rename = "commandId")]
        command_id: String,
    },
    Start {
        #[serde(rename = "commandId")]
        command_id: String,
    },
    AddBot {
        #[serde(rename = "commandId")]
        command_id: String,
    },
    RemoveBot {
        #[serde(rename = "playerId")]
        player_id: String,
        #[serde(rename = "commandId")]
        command_id: String,
    },
    Act {
        action: ActionWire,
        #[serde(rename = "commandId")]
        command_id: String,
    },
    Pass {
        #[serde(rename = "commandId")]
        command_id: String,
    },
    Challenge {
        #[serde(rename = "commandId")]
        command_id: String,
    },
    Block {
        claim: Role,
        #[serde(rename = "commandId")]
        command_id: String,
    },
    Prove {
        #[serde(rename = "cardIndex")]
        card_index: usize,
        #[serde(rename = "commandId")]
        command_id: String,
    },
    Concede {
        #[serde(rename = "commandId")]
        command_id: String,
    },
    LoseInfluence {
        #[serde(rename = "cardIndex")]
        card_index: usize,
        #[serde(rename = "commandId")]
        command_id: String,
    },
    Exchange {
        keep: Vec<usize>,
        #[serde(rename = "commandId")]
        command_id: String,
    },
    Rematch {
        #[serde(rename = "commandId")]
        command_id: String,
    },
    Leave {
        #[serde(rename = "commandId")]
        command_id: String,
    },
}

impl ClientMsg {
    pub fn command_id(&self) -> &str {
        match self {
            ClientMsg::Create { command_id, .. }
            | ClientMsg::Join { command_id, .. }
            | ClientMsg::Reconnect { command_id, .. }
            | ClientMsg::Start { command_id }
            | ClientMsg::AddBot { command_id }
            | ClientMsg::RemoveBot { command_id, .. }
            | ClientMsg::Act { command_id, .. }
            | ClientMsg::Pass { command_id }
            | ClientMsg::Challenge { command_id }
            | ClientMsg::Block { command_id, .. }
            | ClientMsg::Prove { command_id, .. }
            | ClientMsg::Concede { command_id }
            | ClientMsg::LoseInfluence { command_id, .. }
            | ClientMsg::Exchange { command_id, .. }
            | ClientMsg::Rematch { command_id }
            | ClientMsg::Leave { command_id } => command_id,
        }
    }

    pub fn is_handshake(&self) -> bool {
        matches!(
            self,
            ClientMsg::Create { .. } | ClientMsg::Join { .. } | ClientMsg::Reconnect { .. }
        )
    }
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum ActionWire {
    Income,
    ForeignAid,
    Coup { target: String },
    Tax,
    Assassinate { target: String },
    Steal { target: String },
    Exchange,
}

impl ActionWire {
    pub fn into_action(self) -> Result<Action, &'static str> {
        Ok(match self {
            ActionWire::Income => Action::Income,
            ActionWire::ForeignAid => Action::ForeignAid,
            ActionWire::Tax => Action::Tax,
            ActionWire::Exchange => Action::Exchange,
            ActionWire::Coup { target } => Action::Coup {
                target: parse_player(&target)?,
            },
            ActionWire::Assassinate { target } => Action::Assassinate {
                target: parse_player(&target)?,
            },
            ActionWire::Steal { target } => Action::Steal {
                target: parse_player(&target)?,
            },
        })
    }
}

pub fn parse_player(raw: &str) -> Result<PlayerId, &'static str> {
    PlayerId::parse(raw).ok_or("bad_player")
}

pub fn parse_client(text: &str) -> Result<ClientMsg, String> {
    serde_json::from_str(text).map_err(|e| e.to_string())
}

pub fn to_command(msg: &ClientMsg) -> Result<Command, &'static str> {
    Ok(match msg {
        ClientMsg::Act { action, .. } => Command::Act {
            action: action.clone().into_action()?,
        },
        ClientMsg::Pass { .. } => Command::Pass,
        ClientMsg::Challenge { .. } => Command::Challenge,
        ClientMsg::Block { claim, .. } => Command::Block { claim: *claim },
        ClientMsg::Prove { card_index, .. } => Command::Prove {
            card_index: *card_index,
        },
        ClientMsg::Concede { .. } => Command::Concede,
        ClientMsg::LoseInfluence { card_index, .. } => Command::LoseInfluence {
            card_index: *card_index,
        },
        ClientMsg::Exchange { keep, .. } => Command::ExchangeKeep { keep: keep.clone() },
        _ => return Err("not_game_command"),
    })
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ServerMsg {
    Welcome {
        #[serde(rename = "commandId")]
        command_id: String,
        #[serde(rename = "playerId")]
        player_id: String,
        token: String,
        code: String,
        #[serde(rename = "invitePath")]
        invite_path: String,
    },
    Ack {
        #[serde(rename = "commandId")]
        command_id: String,
    },
    Error {
        #[serde(rename = "commandId")]
        command_id: String,
        code: String,
        message: String,
    },
    Snapshot {
        view: Box<RoomSnapshot>,
    },
}

impl ServerMsg {
    pub fn error(command_id: impl Into<String>, code: &str, message: impl Into<String>) -> Self {
        ServerMsg::Error {
            command_id: command_id.into(),
            code: code.to_string(),
            message: message.into(),
        }
    }
}

impl Clone for ActionWire {
    fn clone(&self) -> Self {
        match self {
            ActionWire::Income => ActionWire::Income,
            ActionWire::ForeignAid => ActionWire::ForeignAid,
            ActionWire::Coup { target } => ActionWire::Coup {
                target: target.clone(),
            },
            ActionWire::Tax => ActionWire::Tax,
            ActionWire::Assassinate { target } => ActionWire::Assassinate {
                target: target.clone(),
            },
            ActionWire::Steal { target } => ActionWire::Steal {
                target: target.clone(),
            },
            ActionWire::Exchange => ActionWire::Exchange,
        }
    }
}
