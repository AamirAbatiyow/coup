use thiserror::Error;

use crate::ids::{CardId, PlayerId};

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum Reject {
    #[error("game has not started")]
    NotStarted,
    #[error("game already started")]
    AlreadyStarted,
    #[error("game is over")]
    GameOver,
    #[error("player count must be 2 to 6, got {0}")]
    BadPlayerCount(u8),
    #[error("player {0} is not in this game")]
    UnknownPlayer(PlayerId),
    #[error("player {0} is eliminated")]
    Eliminated(PlayerId),
    #[error("illegal command in the current phase")]
    Illegal,
    #[error("player {0} does not hold card {1}")]
    MissingCard(PlayerId, CardId),
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum FoldError {
    #[error("event log is empty")]
    Empty,
    #[error("first event must be GameStarted")]
    MissingStart,
    #[error("GameStarted appeared after the game began")]
    DuplicateStart,
    #[error("cannot apply {event} in phase {phase}")]
    Unexpected { event: String, phase: String },
    #[error("card {0} is not in the expected zone")]
    MissingCard(CardId),
    #[error("player {0} is not in this game")]
    UnknownPlayer(PlayerId),
    #[error("deck replacement is not a permutation of the current deck")]
    BadShuffle,
    #[error("coin movement of {amount} is not possible")]
    BadCoins { amount: u16 },
    #[error("exchange pool is invalid")]
    BadExchange,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum InvariantError {
    #[error("{0}")]
    Message(String),
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum DebugError {
    #[error("event {0} is past the end of the log")]
    UnknownSeq(u64),
    #[error("turn {0} is not in the log")]
    UnknownTurn(u32),
    #[error("phase {phase} was not reached on turn {turn}")]
    UnknownPhase { turn: u32, phase: String },
    #[error(transparent)]
    Fold(#[from] FoldError),
}

#[derive(Debug, Error)]
pub enum TraceError {
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Reject(#[from] Reject),
    #[error(transparent)]
    Fold(#[from] FoldError),
    #[error(transparent)]
    Invariant(#[from] InvariantError),
    #[error("simulation exceeded {0} commands without finishing")]
    StepLimit(u32),
    #[error("no legal commands in a non-terminal state")]
    Deadlock,
}
