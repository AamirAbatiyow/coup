//! Wire messages shared by the room actor and client actors.
//!
//! The real server splits HTTP create/join from WebSocket hello/command.
//! The model keeps that split: `Create`/`Join` assign seats and tokens,
//! then `Hello` binds a connection to a token.

use crate::game::{GameCmd, Phase, SeatId};

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Token(pub u8);

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct CmdId(pub u8);

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum ErrCode {
    Unauthorized,
    NotFound,
    Forbidden,
    WrongPhase,
    RoomFull,
    AlreadyStarted,
    SpoofedPlayer,
    IllegalAction,
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Snapshot {
    pub seq: u8,
    pub started: bool,
    pub host: SeatId,
    pub seat_count: u8,
    pub connected_mask: u8,
    pub phase: Phase,
    pub winner: Option<SeatId>,
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Msg {
    Create,
    Join,
    Hello { token: Token },
    Disconnect,
    Start,
    Command {
        command_id: CmdId,
        command: GameCmd,
        claimed_seat: Option<SeatId>,
    },
    SeatAssigned {
        seat: SeatId,
        token: Token,
        host: SeatId,
    },
    Welcome {
        seat: SeatId,
        token: Token,
        host: SeatId,
    },
    Snapshot(Snapshot),
    Error { code: ErrCode },
    Replaced,
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Timer {}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Choice {
    Start,
    Play(GameCmd),
    Disconnect,
    Reconnect,
    RetryJoin,
    Idle,
}
