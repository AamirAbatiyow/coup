use thiserror::Error;

/// Protocol failures at the wire boundary or during delta apply.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ProtoError {
    #[error("frame shorter than {HEADER_LEN}-byte header")]
    TruncatedHeader,
    #[error("bad magic")]
    BadMagic,
    #[error("unsupported protocol version {0}")]
    UnsupportedVersion(u8),
    #[error("unknown codec {0}")]
    UnknownCodec(u8),
    #[error("unknown frame kind {0}")]
    UnknownKind(u8),
    #[error("payload length {declared} exceeds remaining {remaining} bytes")]
    TruncatedPayload { declared: u32, remaining: usize },
    #[error("payload length {0} exceeds max {MAX_PAYLOAD_LEN}")]
    PayloadTooLarge(u32),
    #[error("trailing bytes after frame")]
    TrailingBytes,
    #[error("json codec error: {0}")]
    Json(String),
    #[error("postcard codec error: {0}")]
    Postcard(String),
    #[error("delta base seq {base} does not match client seq {client}")]
    BaseSeqMismatch { base: u32, client: u32 },
    #[error("patch targets unknown player {0}")]
    UnknownPlayer(u8),
    #[error("player id {0} is outside 0..6")]
    InvalidPlayer(u8),
    #[error("resync history does not cover seq {0}")]
    HistoryMiss(u32),
}

pub const HEADER_LEN: usize = 14;
pub const MAX_PAYLOAD_LEN: u32 = 64 * 1024;
