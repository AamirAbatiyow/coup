//! Stateright model checker for the Coup multiplayer room actor protocol.

pub mod client;
pub mod config;
pub mod game;
pub mod model;
pub mod node;
pub mod protocol;
pub mod room;

pub use config::{Config, Guards, Mode};
pub use model::{build_model, RoomModel};

use stateright::actor::ActorModelAction;
use stateright::{Checker, Model};

pub const ALWAYS_PROPERTIES: [&str; 4] = [
    "no_double_seat_ownership",
    "no_double_challenge_resolution",
    "idempotent_command_processing",
    "single_host_when_nonempty",
];

pub const SOMETIMES_PROPERTIES: [&str; 3] = [
    "game_completes_with_winner",
    "reconnect_succeeds_mid_game",
    "host_failover_succeeds",
];

pub fn format_path(path: &stateright::Path<<RoomModel as Model>::State, ActorModelAction<crate::protocol::Msg, crate::protocol::Choice, crate::protocol::Timer>>) -> String {
    let mut out = String::new();
    for (i, (_state, action)) in path.clone().into_vec().into_iter().enumerate() {
        if let Some(action) = action {
            out.push_str(&format!("  {:>2}. {:?}\n", i, action));
        }
    }
    out
}

pub fn always_violations<C>(checker: &C) -> Vec<&'static str>
where
    C: Checker<RoomModel>,
    RoomModel: Model,
{
    ALWAYS_PROPERTIES
        .iter()
        .copied()
        .filter(|name| checker.discovery(name).is_some())
        .collect()
}
