mod engine;
mod types;
mod view;

pub use engine::{apply, legal_commands, new_game, new_game_ordered, winner};
pub use types::{
    Action, Card, CardId, Command, CommandBuf, EngineError, GameState, Phase, Player, PlayerId,
    Role, BANK_TOTAL, DECK_SIZE, MAX_COMMANDS, MAX_PLAYERS,
};
pub use view::{project_for_player, PhaseView, PlayerPublic, PlayerView};

pub fn check_invariants(state: &GameState) -> Result<(), EngineError> {
    engine::check_invariants(state)
}
