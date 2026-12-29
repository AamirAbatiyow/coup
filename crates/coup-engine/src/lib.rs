//! Pure Coup rules engine. Hidden cards stay on [`GameState`]; clients receive
//! [`ProjectedState`] only.

mod apply;
mod create;
mod invariants;
mod legal;
mod project;
mod query;
mod rng;
mod types;

pub use apply::{apply, current_actor};
pub use create::{create_game, create_game_from_setup, CreateGameInput};
pub use invariants::{assert_invariants, check_invariants, InvariantFailure};
pub use legal::{has_legal_move, legal_moves, legal_moves_for_player};
pub use project::{hidden_card_ids_for_viewer, project_state_for_player};
pub use query::{
    claimed_role_for_action, collect_all_cards, is_blockable, legal_block_roles, living_ids,
    living_players,
};
pub use rng::{create_rng, shuffle, Mulberry32, Rng};
pub use types::{
    cards_from_roles, is_player_id, role_counts, role_index, standard_deck, Action, ApplyResult,
    Card, ChallengeSource, Command, Continuation, EngineError, ErrorCode, GameSetup,
    GameSetupPlayer, GameState, LegalMove, Phase, PlayerState, ProjectedCard, ProjectedPhase,
    ProjectedPlayer, ProjectedState, PublicCard, Role, ASSASSINATE_COST, CARD_COUNT,
    COPIES_PER_ROLE, COUP_COST, DEFAULT_BANK, MUST_COUP_COINS, ROLES, STARTING_INFLUENCE,
};
