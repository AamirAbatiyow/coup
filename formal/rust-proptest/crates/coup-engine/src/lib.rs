//! Fast Rust Coup engine mirroring `packages/coup-engine`.

mod apply;
mod create;
mod invariants;
mod legal;
mod project;
mod query;

pub use apply::{apply, current_actor};
pub use create::{create_game, create_world};
pub use invariants::{assert_invariants, check_invariants, InvariantFailure};
pub use legal::{has_legal_move, legal_moves, legal_moves_for_player};
pub use project::{
    hidden_card_ids_for_viewer, project_state_for_player, projection_contains_hidden,
};
pub use query::{collect_all_cards, living_ids, living_players};
