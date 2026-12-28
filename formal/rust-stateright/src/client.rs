//! Client actor. Handshake is automatic. Nondeterminism is limited to the
//! races the room protocol must survive: challenge vs pass, disconnect, and
//! reconnect.

use crate::config::{Config, Mode};
use crate::game::{pending_contains, GameCmd, Phase, SeatId};
use crate::node::Node;
use crate::protocol::{Choice, CmdId, ErrCode, Msg, Snapshot, Token};
use stateright::actor::{Id, Out};

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct ClientState {
    pub index: u8,
    pub token: Option<Token>,
    pub seat: Option<SeatId>,
    pub host: Option<SeatId>,
    pub joined: bool,
    pub bound: bool,
    pub locally_disconnected: bool,
    pub disconnected_once: bool,
    pub reconnected: bool,
    pub join_retries: u8,
    pub commands_sent: u8,
    pub next_cmd: u8,
    pub waiting_for_reply: bool,
    pub last_seq: u8,
    pub view: Option<Snapshot>,
    pub pending_choice: bool,
}

impl ClientState {
    pub fn new(index: u8) -> Self {
        Self {
            index,
            token: None,
            seat: None,
            host: None,
            joined: false,
            bound: false,
            locally_disconnected: false,
            disconnected_once: false,
            reconnected: false,
            join_retries: 0,
            commands_sent: 0,
            next_cmd: 1,
            waiting_for_reply: false,
            last_seq: 0,
            view: None,
            pending_choice: false,
        }
    }
}

fn room_id() -> Id {
    Id::from(0)
}

pub fn client_on_start(cfg: &Config, index: u8, o: &mut Out<Node>) -> ClientState {
    let mut state = ClientState::new(index);
    match cfg.mode {
        Mode::Session => {
            if index == 0 {
                o.send(room_id(), Msg::Create);
            } else {
                o.send(room_id(), Msg::Join);
            }
        }
        Mode::Match => {
            state.token = Some(Token(index + 1));
            state.seat = Some(SeatId(index));
            state.host = Some(SeatId(0));
            state.joined = true;
            state.bound = true;
            state.last_seq = 1;
            state.view = Some(Snapshot {
                seq: 1,
                started: true,
                host: SeatId(0),
                seat_count: cfg.client_count,
                connected_mask: (1u8 << cfg.client_count) - 1,
                phase: Phase::AwaitAction { actor: SeatId(0) },
                winner: None,
            });
            maybe_choose(cfg, &mut state, o);
        }
    }
    state
}

pub fn client_on_msg(cfg: &Config, state: &mut ClientState, msg: Msg, o: &mut Out<Node>) {
    match msg {
        Msg::SeatAssigned { seat, token, host } => {
            state.token = Some(token);
            state.seat = Some(seat);
            state.host = Some(host);
            state.joined = true;
            o.send(room_id(), Msg::Hello { token });
        }
        Msg::Welcome { seat, token, host } => {
            if state.bound && state.token == Some(token) && !state.locally_disconnected {
                return;
            }
            state.token = Some(token);
            state.seat = Some(seat);
            state.host = Some(host);
            state.bound = true;
            state.locally_disconnected = false;
            state.waiting_for_reply = false;
            if state.disconnected_once {
                state.reconnected = true;
            }
            maybe_choose(cfg, state, o);
        }
        Msg::Snapshot(snap) => {
            if snap.seq > state.last_seq {
                state.last_seq = snap.seq;
                state.view = Some(snap);
            }
            if state.locally_disconnected {
                return;
            }
            state.waiting_for_reply = false;
            maybe_choose(cfg, state, o);
        }
        Msg::Error { code } => {
            state.waiting_for_reply = false;
            if matches!(code, ErrCode::NotFound) && !state.joined && state.join_retries < 2 {
                state.join_retries = state.join_retries.saturating_add(1);
                o.send(room_id(), Msg::Join);
                return;
            }
            maybe_choose(cfg, state, o);
        }
        Msg::Replaced => {
            state.bound = false;
        }
        _ => {}
    }
}

pub fn client_on_random(cfg: &Config, state: &mut ClientState, choice: Choice, o: &mut Out<Node>) {
    state.pending_choice = false;
    match choice {
        Choice::Idle | Choice::RetryJoin => {}
        Choice::Start => {
            o.send(room_id(), Msg::Start);
            state.waiting_for_reply = true;
        }
        Choice::Play(command) => {
            if state.commands_sent >= cfg.max_commands_per_client {
                return;
            }
            let command_id = CmdId(state.next_cmd);
            state.next_cmd = state.next_cmd.saturating_add(1);
            state.commands_sent = state.commands_sent.saturating_add(1);
            o.send(
                room_id(),
                Msg::Command {
                    command_id,
                    command,
                    claimed_seat: None,
                },
            );
            if cfg.retransmit_commands {
                o.send(
                    room_id(),
                    Msg::Command {
                        command_id,
                        command,
                        claimed_seat: None,
                    },
                );
            }
            state.waiting_for_reply = true;
        }
        Choice::Disconnect => {
            if state.disconnected_once || !state.bound {
                return;
            }
            o.send(room_id(), Msg::Disconnect);
            state.bound = false;
            state.locally_disconnected = true;
            state.disconnected_once = true;
            maybe_choose(cfg, state, o);
        }
        Choice::Reconnect => {
            if let Some(token) = state.token {
                o.send(room_id(), Msg::Hello { token });
                state.waiting_for_reply = true;
            }
        }
    }
}

fn maybe_choose(cfg: &Config, state: &mut ClientState, o: &mut Out<Node>) {
    if state.pending_choice || state.waiting_for_reply {
        return;
    }
    if state.locally_disconnected {
        state.pending_choice = true;
        o.choose_random("client", vec![Choice::Reconnect]);
        return;
    }
    if !state.bound {
        return;
    }
    let Some(view) = state.view.clone() else {
        return;
    };
    let Some(seat) = state.seat else {
        return;
    };
    let choices = legal_choices(cfg, state, &view, seat);
    if choices.is_empty() {
        return;
    }
    if choices.len() == 1 {
        client_on_random(cfg, state, choices[0], o);
        return;
    }
    state.pending_choice = true;
    o.choose_random("client", choices);
}

fn legal_choices(cfg: &Config, state: &ClientState, view: &Snapshot, seat: SeatId) -> Vec<Choice> {
    let mut choices = Vec::new();
    if cfg.mode == Mode::Session {
        if !view.started && view.host == seat && view.seat_count >= 2 {
            choices.push(Choice::Start);
        }
        maybe_disconnect(state, view, &mut choices);
        return choices;
    }
    if matches!(view.phase, Phase::GameOver { .. }) {
        maybe_disconnect(state, view, &mut choices);
        return choices;
    }
    if state.commands_sent < cfg.max_commands_per_client {
        match view.phase {
            Phase::AwaitAction { actor } if actor == seat => {
                if cfg.play_foreign_aid {
                    choices.push(Choice::Play(GameCmd::ForeignAid));
                } else {
                    choices.push(Choice::Play(GameCmd::Tax));
                }
            }
            Phase::AwaitActionChallenge { actor, pending, .. } if actor != seat => {
                if pending_contains(pending, seat) {
                    choices.push(Choice::Play(GameCmd::Challenge));
                }
            }
            Phase::AwaitProve { claimant, .. } if claimant == seat => {
                choices.push(Choice::Play(GameCmd::Concede));
            }
            Phase::AwaitBlock { pending, .. } => {
                if pending_contains(pending, seat) {
                    choices.push(Choice::Play(GameCmd::Block));
                }
            }
            Phase::AwaitBlockChallenge {
                blocker, pending, ..
            } if blocker != seat => {
                if pending_contains(pending, seat) {
                    choices.push(Choice::Play(GameCmd::Challenge));
                }
            }
            _ => {}
        }
    }
    maybe_disconnect(state, view, &mut choices);
    choices
}

fn maybe_disconnect(state: &ClientState, view: &Snapshot, choices: &mut Vec<Choice>) {
    if state.disconnected_once || !view.started || state.index > 0 {
        return;
    }
    if let Phase::AwaitProve { claimant, .. } = view.phase {
        if state.seat == Some(claimant) {
            return;
        }
    }
    choices.push(Choice::Disconnect);
}
