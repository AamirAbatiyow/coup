mod api;
mod apply;
mod create;
mod format;
mod invariants;
mod legal;
mod project;
mod query;
mod rng;
mod types;

pub use api::{
    apply_json, create_game_json, format_action_summary_json, legal_actions_json,
    project_state_json, replay_game_json, replay_step_json, validate_move_json,
};
pub use apply::apply;
pub use create::create_game;
pub use format::format_action_summary;
pub use invariants::check_invariants;
pub use legal::{legal_moves, legal_moves_for_player};
pub use project::{hidden_card_ids_for_viewer, project_state_for_player};
pub use query::view_from_state;
pub use types::*;

use wasm_bindgen::prelude::*;

fn js_error(error: EngineError) -> JsError {
    JsError::new(&format!("{:?}: {}", error.code, error.message))
}

#[wasm_bindgen]
pub fn legal_actions(state_json: &str, player_id: &str) -> Result<String, JsError> {
    legal_actions_json(state_json, player_id).map_err(js_error)
}

#[wasm_bindgen]
pub fn validate_move(
    state_json: &str,
    player_id: &str,
    command_json: &str,
) -> Result<String, JsError> {
    validate_move_json(state_json, player_id, command_json).map_err(js_error)
}

#[wasm_bindgen(js_name = format_action_summary)]
pub fn format_action_summary_js(command_json: &str) -> Result<String, JsError> {
    format_action_summary_json(command_json).map_err(js_error)
}

#[wasm_bindgen]
pub fn replay_step(
    state_json: &str,
    player_id: &str,
    command_json: &str,
) -> Result<String, JsError> {
    replay_step_json(state_json, player_id, command_json).map_err(js_error)
}

#[wasm_bindgen(js_name = create_game)]
pub fn create_game_js(request_json: &str) -> Result<String, JsError> {
    create_game_json(request_json).map_err(js_error)
}

#[wasm_bindgen]
pub fn replay_game(log_json: &str) -> Result<String, JsError> {
    replay_game_json(log_json).map_err(js_error)
}

#[wasm_bindgen]
pub fn project_state(state_json: &str, player_id: &str) -> Result<String, JsError> {
    project_state_json(state_json, player_id).map_err(js_error)
}
