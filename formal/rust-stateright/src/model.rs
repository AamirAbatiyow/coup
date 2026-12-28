//! Actor model of the Coup room protocol over an async, reordering,
//! lossy, duplicating network.

use crate::config::Config;
use crate::game::Phase;
use crate::node::{Node, NodeState};
use crate::room::RoomState;
use stateright::actor::{ActorModel, LossyNetwork, Network};
use stateright::Expectation;
use std::collections::BTreeSet;
use std::sync::Arc;

pub type RoomModel = ActorModel<Node, Config, ()>;

pub fn room_state(state: &stateright::actor::ActorModelState<Node>) -> &RoomState {
    match state.actor_states[0].as_ref() {
        NodeState::Room(room) => room,
        NodeState::Client(_) => panic!("actor 0 must be the room"),
    }
}

pub fn build_model(cfg: Config) -> RoomModel {
    let shared = Arc::new(cfg.clone());
    let mut model = ActorModel::new(cfg.clone(), ()).actor(Node::Room {
        cfg: Arc::clone(&shared),
    });
    for index in 0..cfg.client_count {
        model = model.actor(Node::Client {
            cfg: Arc::clone(&shared),
            index,
        });
    }
    let network = if cfg.duplicating_network {
        Network::new_unordered_duplicating([])
    } else if cfg.unordered {
        Network::new_unordered_nonduplicating([])
    } else {
        // Per-socket order matches the real WebSocket. Messages from different
        // clients still race at the room actor, which is the join/challenge
        // interleaving the protocol must survive.
        Network::new_ordered([])
    };
    model
        .init_network(network)
        .lossy_network(if cfg.lossy {
            LossyNetwork::Yes
        } else {
            LossyNetwork::No
        })
        .within_boundary(within_boundary)
        .property(
            Expectation::Always,
            "no_double_seat_ownership",
            |_, state| no_double_seat_ownership(state),
        )
        .property(
            Expectation::Always,
            "no_double_challenge_resolution",
            |_, state| no_double_challenge_resolution(state),
        )
        .property(
            Expectation::Always,
            "idempotent_command_processing",
            |_, state| idempotent_command_processing(state),
        )
        .property(
            Expectation::Always,
            "single_host_when_nonempty",
            |_, state| single_host_when_nonempty(state),
        )
        .property(
            Expectation::Sometimes,
            "game_completes_with_winner",
            |_, state| game_completes_with_winner(state),
        )
        .property(
            Expectation::Sometimes,
            "reconnect_succeeds_mid_game",
            |_, state| reconnect_succeeds_mid_game(state),
        )
        .property(
            Expectation::Sometimes,
            "host_failover_succeeds",
            |_, state| host_failover_succeeds(state),
        )
}

fn within_boundary(cfg: &Config, state: &stateright::actor::ActorModelState<Node>) -> bool {
    if state.network.len() > cfg.max_network {
        return false;
    }
    let room = room_state(state);
    room.handled <= cfg.max_handled
}

pub fn no_double_seat_ownership(state: &stateright::actor::ActorModelState<Node>) -> bool {
    let room = room_state(state);
    let mut tokens = BTreeSet::new();
    let mut seats = BTreeSet::new();
    for seat in &room.seats {
        if !tokens.insert(seat.token) {
            return false;
        }
        if !seats.insert(seat.id) {
            return false;
        }
    }
    let mut claimed = BTreeSet::new();
    for actor in state.actor_states.iter().skip(1) {
        if let NodeState::Client(client) = actor.as_ref() {
            if let (Some(seat), Some(token)) = (client.seat, client.token) {
                match room.seats.iter().find(|s| s.id == seat) {
                    Some(owned) if owned.token == token => {}
                    _ => return false,
                }
                if !claimed.insert(seat) {
                    return false;
                }
            }
        }
    }
    true
}

pub fn no_double_challenge_resolution(state: &stateright::actor::ActorModelState<Node>) -> bool {
    let room = room_state(state);
    if room.max_challenge_resolutions > 1 || room.max_block_resolutions > 1 {
        return false;
    }
    if let Some(game) = &room.game {
        if game.challenge_resolutions > 1 || game.block_resolutions > 1 {
            return false;
        }
    }
    true
}

pub fn idempotent_command_processing(state: &stateright::actor::ActorModelState<Node>) -> bool {
    let room = room_state(state);
    if room.duplicate_reapplied {
        return false;
    }
    room.apply_counts.values().all(|count| *count <= 1)
}

pub fn single_host_when_nonempty(state: &stateright::actor::ActorModelState<Node>) -> bool {
    let room = room_state(state);
    if room.seats.is_empty() {
        return room.host.is_none();
    }
    match room.host {
        Some(host) => room.seats.iter().any(|s| s.id == host),
        None => false,
    }
}

pub fn game_completes_with_winner(state: &stateright::actor::ActorModelState<Node>) -> bool {
    let room = room_state(state);
    matches!(
        room.game.as_ref().map(|g| g.phase),
        Some(Phase::GameOver { .. })
    ) && room
        .game
        .as_ref()
        .and_then(|g| g.living_winner())
        .is_some()
}

pub fn reconnect_succeeds_mid_game(state: &stateright::actor::ActorModelState<Node>) -> bool {
    let room = room_state(state);
    if !room.started || room.reconnects_mid_game == 0 {
        return false;
    }
    state.actor_states.iter().skip(1).any(|actor| {
        if let NodeState::Client(client) = actor.as_ref() {
            client.reconnected
                && client.bound
                && client.seat.is_some()
                && client
                    .seat
                    .and_then(|id| room.seats.iter().find(|s| s.id == id))
                    .map(|s| s.connected && Some(s.token) == client.token)
                    .unwrap_or(false)
        } else {
            false
        }
    })
}

pub fn host_failover_succeeds(state: &stateright::actor::ActorModelState<Node>) -> bool {
    let room = room_state(state);
    match (room.original_host, room.host) {
        (Some(original), Some(current)) if original != current => {
            room.host_failovers > 0
                && room.seats.iter().any(|s| s.id == current && s.connected)
                && room
                    .seats
                    .iter()
                    .find(|s| s.id == original)
                    .map(|s| !s.connected)
                    .unwrap_or(false)
        }
        _ => false,
    }
}
