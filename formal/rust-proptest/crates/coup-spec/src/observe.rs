use coup_obs::{project_for, GameState, PlayerId, ProjectedState};

/// Player-facing view defined by the hidden-information rules.
pub fn project_state_for_player(state: &GameState, viewer: PlayerId) -> ProjectedState {
    project_for(state, viewer)
}
