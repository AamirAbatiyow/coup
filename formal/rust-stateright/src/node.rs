//! Unified actor type. `ActorModel` requires every participant to share one
//! `Actor` implementation, so the room and the clients are variants of `Node`.

use crate::client::{
    client_on_msg, client_on_random, client_on_start, ClientState,
};
use crate::config::Config;
use crate::protocol::{Choice, Msg, Timer};
use crate::room::{room_on_msg, room_on_start, RoomState};
use stateright::actor::{Actor, Id, Out};
use std::borrow::Cow;
use std::sync::Arc;

#[derive(Clone)]
pub enum Node {
    Room { cfg: Arc<Config> },
    Client { cfg: Arc<Config>, index: u8 },
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum NodeState {
    Room(RoomState),
    Client(ClientState),
}

impl Actor for Node {
    type Msg = Msg;
    type Timer = Timer;
    type State = NodeState;
    type Storage = ();
    type Random = Choice;

    fn on_start(&self, _id: Id, _storage: &Option<Self::Storage>, o: &mut Out<Self>) -> Self::State {
        match self {
            Node::Room { cfg } => NodeState::Room(room_on_start(cfg)),
            Node::Client { cfg, index } => NodeState::Client(client_on_start(cfg, *index, o)),
        }
    }

    fn on_msg(
        &self,
        _id: Id,
        state: &mut Cow<Self::State>,
        src: Id,
        msg: Self::Msg,
        o: &mut Out<Self>,
    ) {
        match (self, state.to_mut()) {
            (Node::Room { cfg }, NodeState::Room(room)) => room_on_msg(cfg, room, src, msg, o),
            (Node::Client { cfg, .. }, NodeState::Client(client)) => {
                client_on_msg(cfg, client, msg, o)
            }
            _ => {}
        }
    }

    fn on_random(
        &self,
        _id: Id,
        state: &mut Cow<Self::State>,
        random: &Self::Random,
        o: &mut Out<Self>,
    ) {
        if let (Node::Client { cfg, .. }, NodeState::Client(client)) = (self, state.to_mut()) {
            client_on_random(cfg, client, *random, o);
        }
    }
}
