//! Room actor matching `src/server/index.ts`.
//!
//! The real process serializes every room mutation on `enqueue`. An actor
//! mailbox is the same contract: one message is applied at a time. Seat
//! assignment, token rebind, host transfer, command deduplication, and
//! challenge/block resolution all live here.

use crate::config::{Config, Mode};
use crate::game::{Game, GameCmd, Phase, SeatId, MAX_SEATS};
use crate::protocol::{CmdId, ErrCode, Msg, Snapshot, Token};
use stateright::actor::{Id, Out};
use std::collections::BTreeMap;

use crate::node::Node;

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct Seat {
    pub id: SeatId,
    pub token: Token,
    pub connected: bool,
    pub socket: Option<u8>,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Processed {
    pub ok: bool,
    pub fingerprint_after: u64,
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct RoomState {
    pub created: bool,
    pub host: Option<SeatId>,
    pub original_host: Option<SeatId>,
    pub seats: Vec<Seat>,
    pub started: bool,
    pub game: Option<Game>,
    pub processed: BTreeMap<(u8, u8), Processed>,
    pub seq: u8,
    pub handled: u8,
    pub next_token: u8,
    pub apply_counts: BTreeMap<(u8, u8), u8>,
    pub duplicate_reapplied: bool,
    pub max_challenge_resolutions: u8,
    pub max_block_resolutions: u8,
    pub reconnects_mid_game: u8,
    pub host_failovers: u8,
}

impl RoomState {
    pub fn new() -> Self {
        Self {
            created: false,
            host: None,
            original_host: None,
            seats: Vec::new(),
            started: false,
            game: None,
            processed: BTreeMap::new(),
            seq: 0,
            handled: 0,
            next_token: 1,
            apply_counts: BTreeMap::new(),
            duplicate_reapplied: false,
            max_challenge_resolutions: 0,
            max_block_resolutions: 0,
            reconnects_mid_game: 0,
            host_failovers: 0,
        }
    }

    pub fn seat_by_token(&self, token: Token) -> Option<&Seat> {
        self.seats.iter().find(|s| s.token == token)
    }

    pub fn seat_mut_by_id(&mut self, id: SeatId) -> Option<&mut Seat> {
        self.seats.iter_mut().find(|s| s.id == id)
    }

    pub fn connected_mask(&self) -> u8 {
        let mut mask = 0u8;
        for seat in &self.seats {
            if seat.connected {
                mask |= 1 << seat.id.0;
            }
        }
        mask
    }

    fn alloc_token(&mut self) -> Token {
        let token = Token(self.next_token);
        self.next_token = self.next_token.saturating_add(1);
        token
    }

    fn snapshot(&self) -> Snapshot {
        let mut phase = Phase::Lobby;
        let mut winner = None;
        if let Some(game) = &self.game {
            phase = game.phase;
            winner = match game.phase {
                Phase::GameOver { winner } => Some(winner),
                _ => None,
            };
        }
        Snapshot {
            seq: self.seq,
            started: self.started,
            host: self.host.unwrap_or(SeatId(0)),
            seat_count: self.seats.len() as u8,
            connected_mask: self.connected_mask(),
            phase,
            winner,
        }
    }

    fn broadcast(&mut self, o: &mut Out<Node>) {
        self.seq = self.seq.saturating_add(1);
        let snap = Msg::Snapshot(self.snapshot());
        for seat in &self.seats {
            if let Some(sock) = seat.socket {
                o.send(Id::from(sock as usize), snap.clone());
            }
        }
    }

    /// Matches `transferHost` in `src/server/index.ts`.
    fn transfer_host(&mut self) {
        let Some(host_id) = self.host else {
            return;
        };
        if let Some(host_seat) = self.seats.iter().find(|s| s.id == host_id) {
            if host_seat.connected {
                return;
            }
        }
        if let Some(next) = self.seats.iter().find(|s| s.connected) {
            if Some(next.id) != self.host {
                self.host = Some(next.id);
                self.host_failovers = self.host_failovers.saturating_add(1);
            }
        }
    }

    fn note_resolutions(&mut self) {
        if let Some(game) = &self.game {
            self.max_challenge_resolutions = self
                .max_challenge_resolutions
                .max(game.challenge_resolutions);
            self.max_block_resolutions = self.max_block_resolutions.max(game.block_resolutions);
        }
    }
}

pub fn room_on_start(cfg: &Config) -> RoomState {
    let mut state = RoomState::new();
    if cfg.mode == Mode::Match {
        state.created = true;
        state.host = Some(SeatId(0));
        state.original_host = Some(SeatId(0));
        for i in 0..cfg.client_count {
            let token = state.alloc_token();
            state.seats.push(Seat {
                id: SeatId(i),
                token,
                connected: true,
                socket: Some(i + 1),
            });
        }
        state.game = Some(Game::new(cfg.client_count));
        state.started = true;
        state.seq = 1;
    }
    state
}

pub fn room_on_msg(cfg: &Config, state: &mut RoomState, src: Id, msg: Msg, o: &mut Out<Node>) {
    state.handled = state.handled.saturating_add(1);
    let src_id = usize::from(src) as u8;
    match msg {
        Msg::Create => handle_create(state, src, src_id, o),
        Msg::Join => handle_join(state, src, src_id, o),
        Msg::Hello { token } => handle_hello(state, src, src_id, token, o),
        Msg::Disconnect => handle_disconnect(state, src_id, o),
        Msg::Start => handle_start(state, src_id, o),
        Msg::Command {
            command_id,
            command,
            claimed_seat,
        } => handle_command(cfg, state, src, src_id, command_id, command, claimed_seat, o),
        Msg::SeatAssigned { .. }
        | Msg::Welcome { .. }
        | Msg::Snapshot(_)
        | Msg::Error { .. }
        | Msg::Replaced => {}
    }
}

fn handle_create(state: &mut RoomState, src: Id, src_id: u8, o: &mut Out<Node>) {
    if state.created {
        o.send(src, Msg::Error {
            code: ErrCode::AlreadyStarted,
        });
        return;
    }
    let token = state.alloc_token();
    let seat = Seat {
        id: SeatId(0),
        token,
        connected: false,
        socket: None,
    };
    state.created = true;
    state.host = Some(SeatId(0));
    state.original_host = Some(SeatId(0));
    state.seats.push(seat);
    o.send(
        src,
        Msg::SeatAssigned {
            seat: SeatId(0),
            token,
            host: SeatId(0),
        },
    );
    let _ = src_id;
}

fn handle_join(state: &mut RoomState, src: Id, _src_id: u8, o: &mut Out<Node>) {
    if !state.created {
        o.send(src, Msg::Error {
            code: ErrCode::NotFound,
        });
        return;
    }
    if state.started {
        o.send(src, Msg::Error {
            code: ErrCode::AlreadyStarted,
        });
        return;
    }
    if state.seats.len() >= MAX_SEATS {
        o.send(src, Msg::Error {
            code: ErrCode::RoomFull,
        });
        return;
    }
    let id = SeatId(state.seats.len() as u8);
    let token = state.alloc_token();
    state.seats.push(Seat {
        id,
        token,
        connected: false,
        socket: None,
    });
    o.send(
        src,
        Msg::SeatAssigned {
            seat: id,
            token,
            host: state.host.unwrap_or(SeatId(0)),
        },
    );
}

fn handle_hello(state: &mut RoomState, src: Id, src_id: u8, token: Token, o: &mut Out<Node>) {
    let Some(seat_id) = state.seat_by_token(token).map(|s| s.id) else {
        o.send(src, Msg::Error {
            code: ErrCode::Unauthorized,
        });
        return;
    };
    let was_connected;
    let previous_socket;
    {
        let seat = state.seat_mut_by_id(seat_id).expect("seat exists");
        was_connected = seat.connected;
        previous_socket = seat.socket;
        seat.socket = Some(src_id);
        seat.connected = true;
    }
    if let Some(prev) = previous_socket {
        if prev != src_id {
            o.send(Id::from(prev as usize), Msg::Replaced);
        }
    }
    if state.started && !was_connected {
        state.reconnects_mid_game = state.reconnects_mid_game.saturating_add(1);
    }
    state.transfer_host();
    o.send(
        src,
        Msg::Welcome {
            seat: seat_id,
            token,
            host: state.host.unwrap_or(SeatId(0)),
        },
    );
    state.broadcast(o);
}

fn handle_disconnect(state: &mut RoomState, src_id: u8, o: &mut Out<Node>) {
    let mut found = None;
    for seat in &state.seats {
        if seat.socket == Some(src_id) {
            found = Some(seat.id);
            break;
        }
    }
    let Some(seat_id) = found else {
        return;
    };
    if let Some(seat) = state.seat_mut_by_id(seat_id) {
        seat.socket = None;
        seat.connected = false;
    }
    state.transfer_host();
    state.broadcast(o);
}

fn bound_seat(state: &RoomState, src_id: u8) -> Option<SeatId> {
    state
        .seats
        .iter()
        .find(|s| s.socket == Some(src_id) && s.connected)
        .map(|s| s.id)
}

fn handle_start(state: &mut RoomState, src_id: u8, o: &mut Out<Node>) {
    let Some(seat) = bound_seat(state, src_id) else {
        o.send(
            Id::from(src_id as usize),
            Msg::Error {
                code: ErrCode::Unauthorized,
            },
        );
        return;
    };
    if state.host != Some(seat) {
        o.send(
            Id::from(src_id as usize),
            Msg::Error {
                code: ErrCode::Forbidden,
            },
        );
        return;
    }
    if state.started {
        o.send(
            Id::from(src_id as usize),
            Msg::Error {
                code: ErrCode::WrongPhase,
            },
        );
        return;
    }
    if state.seats.len() < 2 {
        o.send(
            Id::from(src_id as usize),
            Msg::Error {
                code: ErrCode::IllegalAction,
            },
        );
        return;
    }
    state.game = Some(Game::new(state.seats.len() as u8));
    state.started = true;
    state.processed.clear();
    state.apply_counts.clear();
    state.broadcast(o);
}

fn handle_command(
    cfg: &Config,
    state: &mut RoomState,
    src: Id,
    src_id: u8,
    command_id: CmdId,
    command: GameCmd,
    claimed_seat: Option<SeatId>,
    o: &mut Out<Node>,
) {
    let Some(seat) = bound_seat(state, src_id) else {
        o.send(src, Msg::Error {
            code: ErrCode::Unauthorized,
        });
        return;
    };
    if let Some(claimed) = claimed_seat {
        if claimed != seat {
            o.send(src, Msg::Error {
                code: ErrCode::SpoofedPlayer,
            });
            return;
        }
    }
    let Some(game) = state.game.as_mut() else {
        o.send(src, Msg::Error {
            code: ErrCode::WrongPhase,
        });
        return;
    };

    let key = (seat.0, command_id.0);
    if cfg.guards.command_dedup {
        if let Some(prior) = state.processed.get(&key).copied() {
            if !prior.ok {
                o.send(src, Msg::Error {
                    code: ErrCode::IllegalAction,
                });
            }
            let snap = Msg::Snapshot(state.snapshot());
            o.send(src, snap);
            return;
        }
    }

    let before = game.fingerprint();
    let result = game.apply(seat, command, cfg.guards.single_resolution);
    let after = state.game.as_ref().map(|g| g.fingerprint()).unwrap_or(before);
    let ok = result.is_ok();

    let count = state.apply_counts.entry(key).or_insert(0);
    *count = count.saturating_add(1);
    if *count > 1 && after != before {
        state.duplicate_reapplied = true;
    }
    if *count > 1 && !cfg.guards.command_dedup && ok {
        // A second successful apply of the same command id is a dedup failure
        // even if the fingerprint happens to collide.
        state.duplicate_reapplied = true;
    }

    state.processed.insert(
        key,
        Processed {
            ok,
            fingerprint_after: after,
        },
    );
    state.note_resolutions();

    if !ok {
        o.send(src, Msg::Error {
            code: ErrCode::IllegalAction,
        });
        return;
    }
    state.broadcast(o);
}
