use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SecurityError {
    #[error("origin rejected")]
    OriginRejected,
    #[error("rate limited")]
    RateLimited,
    #[error("frame exceeds {max} bytes")]
    FrameTooLarge { max: usize },
    #[error("json depth exceeds {max}")]
    JsonTooDeep { max: usize },
    #[error("malformed frame")]
    Malformed,
    #[error("unauthorized")]
    Unauthorized,
    #[error("spoofed player id")]
    SpoofedPlayer,
    #[error("duplicate command")]
    Replay,
    #[error("out of turn")]
    OutOfTurn,
    #[error("wrong phase")]
    WrongPhase,
    #[error("{0}")]
    Rejected(String),
}

impl SecurityError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::OriginRejected => "origin_rejected",
            Self::RateLimited => "rate_limited",
            Self::FrameTooLarge { .. } => "frame_too_large",
            Self::JsonTooDeep { .. } => "json_too_deep",
            Self::Malformed => "malformed",
            Self::Unauthorized => "unauthorized",
            Self::SpoofedPlayer => "spoofed_player",
            Self::Replay => "replay",
            Self::OutOfTurn => "out_of_turn",
            Self::WrongPhase => "wrong_phase",
            Self::Rejected(_) => "rejected",
        }
    }
}
