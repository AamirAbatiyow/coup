use std::fmt;

/// Failures that can occur while parsing or analyzing a Coup event log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StatsError {
    /// JSON at the crate boundary could not be decoded into events.
    InvalidJson(String),
    /// The event stream violates the stats log contract.
    InvalidLog(String),
    /// Post-game bluff-truth metrics were requested before `GameOver`.
    GameNotOver,
    /// The authoritative log is missing hidden facts required after game over.
    IncompleteAuthoritativeLog(&'static str),
}

impl fmt::Display for StatsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidJson(reason) => write!(f, "invalid event log JSON: {reason}"),
            Self::InvalidLog(reason) => write!(f, "invalid event log: {reason}"),
            Self::GameNotOver => {
                write!(f, "bluff-truth metrics are available only after game over")
            }
            Self::IncompleteAuthoritativeLog(missing) => {
                write!(
                    f,
                    "authoritative log is missing {missing} required for post-game analysis"
                )
            }
        }
    }
}

impl std::error::Error for StatsError {}

pub(crate) fn invalid_log(reason: impl Into<String>) -> StatsError {
    StatsError::InvalidLog(reason.into())
}
