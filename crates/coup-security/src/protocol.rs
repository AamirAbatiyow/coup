use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::SecurityError;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Duke,
    Assassin,
    Captain,
    Ambassador,
    Contessa,
}

impl Role {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Duke => "Duke",
            Self::Assassin => "Assassin",
            Self::Captain => "Captain",
            Self::Ambassador => "Ambassador",
            Self::Contessa => "Contessa",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicCard {
    pub id: String,
    pub role: Role,
}

#[derive(Debug, Clone)]
pub enum ClientMessage {
    Create {
        name: String,
    },
    Join {
        room: String,
        name: String,
    },
    Hello {
        session_token: String,
    },
    Start {
        command_id: String,
    },
    Command {
        command_id: String,
        player_id: Option<String>,
        command: GameCommand,
    },
}

#[derive(Debug, Clone)]
pub enum GameCommand {
    Action {
        action: ActionKind,
        target_id: Option<String>,
    },
    Challenge,
    Block {
        role: Role,
    },
    Pass,
    LoseInfluence {
        card_id: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionKind {
    Income,
    ForeignAid,
    Coup,
    Tax,
    Steal,
    Assassinate,
    Exchange,
}

impl ActionKind {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "income" => Some(Self::Income),
            "foreign_aid" => Some(Self::ForeignAid),
            "coup" => Some(Self::Coup),
            "tax" => Some(Self::Tax),
            "steal" => Some(Self::Steal),
            "assassinate" => Some(Self::Assassinate),
            "exchange" => Some(Self::Exchange),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Income => "income",
            Self::ForeignAid => "foreign_aid",
            Self::Coup => "coup",
            Self::Tax => "tax",
            Self::Steal => "steal",
            Self::Assassinate => "assassinate",
            Self::Exchange => "exchange",
        }
    }

    pub fn claim(self) -> Option<Role> {
        match self {
            Self::Tax => Some(Role::Duke),
            Self::Assassinate => Some(Role::Assassin),
            Self::Steal => Some(Role::Captain),
            Self::Exchange => Some(Role::Ambassador),
            _ => None,
        }
    }

    pub fn needs_target(self) -> bool {
        matches!(self, Self::Coup | Self::Steal | Self::Assassinate)
    }
}

pub fn parse_client_message(value: &Value) -> Result<ClientMessage, SecurityError> {
    let obj = value.as_object().ok_or(SecurityError::Malformed)?;
    let kind = obj
        .get("type")
        .and_then(Value::as_str)
        .ok_or(SecurityError::Malformed)?;
    match kind {
        "create" => Ok(ClientMessage::Create {
            name: parse_name(obj.get("name"))?,
        }),
        "join" => Ok(ClientMessage::Join {
            room: parse_room(obj.get("room"))?,
            name: parse_name(obj.get("name"))?,
        }),
        "hello" => Ok(ClientMessage::Hello {
            session_token: parse_token(obj.get("sessionToken"))?,
        }),
        "start" => Ok(ClientMessage::Start {
            command_id: parse_command_id(obj.get("commandId"))?,
        }),
        "command" => {
            let command_id = parse_command_id(obj.get("commandId"))?;
            let player_id = match obj.get("playerId") {
                None | Some(Value::Null) => None,
                Some(Value::String(id)) if !id.is_empty() && id.len() <= 64 => Some(id.clone()),
                _ => return Err(SecurityError::Malformed),
            };
            let command = parse_game_command(obj.get("command").ok_or(SecurityError::Malformed)?)?;
            Ok(ClientMessage::Command {
                command_id,
                player_id,
                command,
            })
        }
        _ => Err(SecurityError::Malformed),
    }
}

fn parse_game_command(value: &Value) -> Result<GameCommand, SecurityError> {
    let obj = value.as_object().ok_or(SecurityError::Malformed)?;
    let kind = obj
        .get("type")
        .and_then(Value::as_str)
        .ok_or(SecurityError::Malformed)?;
    match kind {
        "action" => {
            let action = obj
                .get("action")
                .and_then(Value::as_str)
                .and_then(ActionKind::parse)
                .ok_or(SecurityError::Malformed)?;
            let target_id = match obj.get("targetId") {
                None | Some(Value::Null) => None,
                Some(Value::String(id)) if !id.is_empty() && id.len() <= 64 => Some(id.clone()),
                _ => return Err(SecurityError::Malformed),
            };
            Ok(GameCommand::Action { action, target_id })
        }
        "challenge" => Ok(GameCommand::Challenge),
        "block" => {
            let role = parse_role(obj.get("role").or_else(|| obj.get("character")))?;
            Ok(GameCommand::Block { role })
        }
        "pass" => Ok(GameCommand::Pass),
        "lose_influence" => {
            let card_id = obj
                .get("cardId")
                .and_then(Value::as_str)
                .filter(|id| !id.is_empty() && id.len() <= 64)
                .ok_or(SecurityError::Malformed)?
                .to_string();
            Ok(GameCommand::LoseInfluence { card_id })
        }
        _ => Err(SecurityError::Malformed),
    }
}

fn parse_name(value: Option<&Value>) -> Result<String, SecurityError> {
    let name = value
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|name| !name.is_empty() && name.len() <= 24)
        .ok_or(SecurityError::Malformed)?;
    if !name
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b' ' || b == b'_' || b == b'-')
    {
        return Err(SecurityError::Malformed);
    }
    Ok(name.to_string())
}

fn parse_room(value: Option<&Value>) -> Result<String, SecurityError> {
    let room = value
        .and_then(Value::as_str)
        .map(|s| s.trim().to_ascii_uppercase())
        .filter(|s| (4..=8).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric()))
        .ok_or(SecurityError::Malformed)?;
    Ok(room)
}

fn parse_token(value: Option<&Value>) -> Result<String, SecurityError> {
    value
        .and_then(Value::as_str)
        .filter(|s| (16..=128).contains(&s.len()))
        .map(str::to_string)
        .ok_or(SecurityError::Malformed)
}

fn parse_command_id(value: Option<&Value>) -> Result<String, SecurityError> {
    value
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty() && s.len() <= 64)
        .map(str::to_string)
        .ok_or(SecurityError::Malformed)
}

fn parse_role(value: Option<&Value>) -> Result<Role, SecurityError> {
    match value.and_then(Value::as_str) {
        Some("Duke") | Some("duke") => Ok(Role::Duke),
        Some("Assassin") | Some("assassin") => Ok(Role::Assassin),
        Some("Captain") | Some("captain") => Ok(Role::Captain),
        Some("Ambassador") | Some("ambassador") => Ok(Role::Ambassador),
        Some("Contessa") | Some("contessa") => Ok(Role::Contessa),
        _ => Err(SecurityError::Malformed),
    }
}

pub fn bind_player_id(claimed: Option<&str>, session_player_id: &str) -> Result<(), SecurityError> {
    match claimed {
        None => Ok(()),
        Some(id) if crate::tokens::constant_time_eq(id, session_player_id) => Ok(()),
        Some(_) => Err(SecurityError::SpoofedPlayer),
    }
}
