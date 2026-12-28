use serde::Deserialize;
use serde_json::{json, Value};

use crate::apply::apply;
use crate::create::create_game;
use crate::format::format_action_summary;
use crate::legal::{is_legal_command, legal_moves, legal_moves_for_player};
use crate::project::{project_state_for_player, view_from_projected};
use crate::query::view_from_state;
use crate::types::{
    Command, EngineError, ErrorCode, GameState, PlayerId, ProjectedState, TableView,
};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreateGameRequest {
    player_ids: Vec<String>,
    seed: u32,
    starting_player_id: Option<String>,
    bank: Option<u32>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReplayLog {
    player_ids: Vec<String>,
    seed: u32,
    starting_player_id: Option<String>,
    bank: Option<u32>,
    steps: Vec<ReplayStep>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReplayStep {
    player_id: String,
    command: Command,
}

fn parse_error(message: impl Into<String>) -> EngineError {
    EngineError::new(ErrorCode::ParseError, message)
}

fn parse_json<T: for<'de> Deserialize<'de>>(raw: &str) -> Result<T, EngineError> {
    serde_json::from_str(raw).map_err(|err| parse_error(err.to_string()))
}

fn parse_table(raw: &str) -> Result<TableView, EngineError> {
    let value: Value = parse_json(raw)?;
    if value.get("deck").is_some() {
        let state: GameState =
            serde_json::from_value(value).map_err(|err| parse_error(err.to_string()))?;
        Ok(view_from_state(&state))
    } else {
        let projected: ProjectedState =
            serde_json::from_value(value).map_err(|err| parse_error(err.to_string()))?;
        Ok(view_from_projected(&projected))
    }
}

fn parse_state(raw: &str) -> Result<GameState, EngineError> {
    parse_json(raw)
}

fn parse_command(raw: &str) -> Result<Command, EngineError> {
    parse_json(raw)
}

fn to_json<T: serde::Serialize>(value: &T) -> Result<String, EngineError> {
    serde_json::to_string(value).map_err(|err| parse_error(err.to_string()))
}

fn error_json(error: EngineError) -> String {
    json!({ "ok": false, "error": error }).to_string()
}

pub fn create_game_json(request_json: &str) -> Result<String, EngineError> {
    let request: CreateGameRequest = parse_json(request_json)?;
    let state = create_game(
        &request.player_ids,
        request.seed,
        request.starting_player_id.as_deref(),
        request.bank,
    )?;
    to_json(&state)
}

pub fn legal_actions_json(state_json: &str, player_id: &str) -> Result<String, EngineError> {
    let view = parse_table(state_json)?;
    if player_id.is_empty() {
        to_json(&legal_moves(&view)?)
    } else {
        let commands = legal_moves_for_player(&view, &PlayerId(player_id.to_string()))?;
        to_json(&commands)
    }
}

pub fn validate_move_json(
    state_json: &str,
    player_id: &str,
    command_json: &str,
) -> Result<String, EngineError> {
    let view = parse_table(state_json)?;
    let command = parse_command(command_json)?;
    let player = PlayerId(player_id.to_string());
    if view.players.iter().all(|entry| entry.id != player) {
        return Ok(error_json(EngineError::new(
            ErrorCode::UnknownPlayer,
            "player is not in this game",
        )));
    }
    match is_legal_command(&view, &player, &command) {
        Ok(true) => Ok(json!({ "ok": true }).to_string()),
        Ok(false) => Ok(error_json(EngineError::new(
            ErrorCode::IllegalMove,
            "move is not legal in the current state",
        ))),
        Err(error) => Ok(error_json(error)),
    }
}

pub fn format_action_summary_json(command_json: &str) -> Result<String, EngineError> {
    let command = parse_command(command_json)?;
    Ok(format_action_summary(&command))
}

pub fn replay_step_json(
    state_json: &str,
    player_id: &str,
    command_json: &str,
) -> Result<String, EngineError> {
    let state = parse_state(state_json)?;
    let command = parse_command(command_json)?;
    match apply(&state, &PlayerId(player_id.to_string()), &command) {
        crate::types::ApplyResult::Ok(next) => to_json(&next),
        crate::types::ApplyResult::Err(error) => Err(error),
    }
}

pub fn replay_game_json(log_json: &str) -> Result<String, EngineError> {
    let log: ReplayLog = parse_json(log_json)?;
    let mut state = create_game(
        &log.player_ids,
        log.seed,
        log.starting_player_id.as_deref(),
        log.bank,
    )?;
    for step in log.steps {
        match apply(&state, &PlayerId(step.player_id), &step.command) {
            crate::types::ApplyResult::Ok(next) => state = next,
            crate::types::ApplyResult::Err(error) => return Err(error),
        }
    }
    to_json(&state)
}

pub fn project_state_json(state_json: &str, player_id: &str) -> Result<String, EngineError> {
    let state = parse_state(state_json)?;
    to_json(&project_state_for_player(
        &state,
        &PlayerId(player_id.to_string()),
    ))
}

pub fn apply_json(state_json: &str, player_id: &str, command_json: &str) -> String {
    match replay_step_json(state_json, player_id, command_json) {
        Ok(state) => json!({ "ok": true, "state": serde_json::from_str::<Value>(&state).unwrap_or(Value::Null) }).to_string(),
        Err(error) => error_json(error),
    }
}
