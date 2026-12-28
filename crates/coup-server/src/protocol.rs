use coup_bot::Difficulty;
use coup_engine::Command;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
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
        #[serde(rename = "playerId")]
        player_id: Option<String>,
        #[serde(rename = "turnId")]
        turn_id: Option<u32>,
        #[serde(rename = "windowId")]
        window_id: Option<u64>,
    },
    Start,
    Rematch,
    AddBot {
        difficulty: Option<String>,
    },
    RemoveBot {
        #[serde(rename = "botId")]
        bot_id: String,
    },
}

pub fn valid_name(name: &str) -> bool {
    let trimmed = name.trim();
    let len = trimmed.chars().count();
    (1..=24).contains(&len)
        && trimmed
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == ' ' || ch == '_' || ch == '-')
}

pub fn valid_room_code(code: &str) -> bool {
    code.len() == 4 && code.chars().all(|ch| ch.is_ascii_alphabetic())
}

pub fn parse_difficulty(value: Option<&str>, fallback_index: usize) -> Difficulty {
    value
        .and_then(Difficulty::parse)
        .unwrap_or_else(|| Difficulty::cycle(fallback_index))
}

pub fn valid_session_token(token: &str) -> bool {
    (16..=128).contains(&token.len())
}
