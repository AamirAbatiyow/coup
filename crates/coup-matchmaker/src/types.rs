use std::fmt;
use std::str::FromStr;

/// Coup tables seat 2 to 6 players.
pub const MIN_PLAYERS: u8 = 2;
pub const MAX_PLAYERS: u8 = 6;

/// Four uppercase letters. Parsed once at the API boundary.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RoomCode([u8; 4]);

impl RoomCode {
    pub const LEN: usize = 4;

    pub fn parse(raw: &str) -> Result<Self, MatchmakerError> {
        let bytes = raw.as_bytes();
        if bytes.len() != Self::LEN {
            return Err(MatchmakerError::InvalidRoomCode);
        }
        let mut out = [0u8; 4];
        for (i, b) in bytes.iter().enumerate() {
            let c = b.to_ascii_uppercase();
            if !c.is_ascii_uppercase() {
                return Err(MatchmakerError::InvalidRoomCode);
            }
            out[i] = c;
        }
        Ok(Self(out))
    }

    pub fn as_str(&self) -> &str {
        // Invariant: every byte is A-Z.
        std::str::from_utf8(&self.0).expect("room code is ascii")
    }

    pub(crate) fn from_random_bytes(bytes: [u8; 4]) -> Self {
        Self(bytes)
    }

    pub(crate) fn shard_index(self, shard_count: usize) -> usize {
        let [a, b, c, d] = self.0;
        let n = (a - b'A') as usize * 26 * 26 * 26
            + (b - b'A') as usize * 26 * 26
            + (c - b'A') as usize * 26
            + (d - b'A') as usize;
        n % shard_count
    }
}

impl fmt::Display for RoomCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl fmt::Debug for RoomCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "RoomCode({})", self.as_str())
    }
}

impl FromStr for RoomCode {
    type Err = MatchmakerError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

/// Stable player identity assigned by the caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PlayerId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Visibility {
    Private,
    Public,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomPhase {
    Lobby,
    InProgress,
    Closed,
}

/// Observable room snapshot. Callers never receive the live lock.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomView {
    pub code: RoomCode,
    pub visibility: Visibility,
    pub phase: RoomPhase,
    pub host: PlayerId,
    pub players: Vec<PlayerId>,
    pub max_players: u8,
    pub open_seats: u8,
    pub created_at_ms: u64,
    pub last_activity_ms: u64,
}

/// Public lobby row. Private rooms never appear here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LobbyEntry {
    pub code: RoomCode,
    pub host: PlayerId,
    pub seated: u8,
    pub max_players: u8,
    pub open_seats: u8,
}

impl From<&RoomView> for LobbyEntry {
    fn from(view: &RoomView) -> Self {
        Self {
            code: view.code,
            host: view.host,
            seated: view.players.len() as u8,
            max_players: view.max_players,
            open_seats: view.open_seats,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuickMatchOutcome {
    Seated(RoomView),
    Waiting,
}

#[derive(Clone, Debug)]
pub struct MatchmakerConfig {
    pub idle_ttl_ms: u64,
    pub abandoned_ttl_ms: u64,
    pub quick_match_size: u8,
    pub default_max_players: u8,
}

impl Default for MatchmakerConfig {
    fn default() -> Self {
        Self {
            idle_ttl_ms: 5 * 60 * 1000,
            abandoned_ttl_ms: 15 * 60 * 1000,
            quick_match_size: 4,
            default_max_players: MAX_PLAYERS,
        }
    }
}

impl MatchmakerConfig {
    pub fn validate(&self) -> Result<(), MatchmakerError> {
        if !(MIN_PLAYERS..=MAX_PLAYERS).contains(&self.quick_match_size) {
            return Err(MatchmakerError::InvalidPlayerCount);
        }
        if !(MIN_PLAYERS..=MAX_PLAYERS).contains(&self.default_max_players) {
            return Err(MatchmakerError::InvalidPlayerCount);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MatchmakerStats {
    pub rooms: usize,
    pub open_public: usize,
    pub queued: usize,
    pub creates: u64,
    pub joins: u64,
    pub lookups: u64,
    pub leaves: u64,
    pub evictions: u64,
    pub matches_formed: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchmakerError {
    InvalidRoomCode,
    InvalidPlayerCount,
    InvalidConfig,
    RoomNotFound,
    RoomFull,
    RoomNotJoinable,
    AlreadyInRoom,
    NotInRoom,
    NotHost,
    PlayerQueued,
    NotQueued,
    CodeSpaceExhausted,
}

impl fmt::Display for MatchmakerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::InvalidRoomCode => "room code must be four letters A-Z",
            Self::InvalidPlayerCount => "player count must be between 2 and 6",
            Self::InvalidConfig => "matchmaker config is invalid",
            Self::RoomNotFound => "room not found",
            Self::RoomFull => "room is full",
            Self::RoomNotJoinable => "room is not accepting players",
            Self::AlreadyInRoom => "player is already in a room",
            Self::NotInRoom => "player is not in that room",
            Self::NotHost => "only the host can start the room",
            Self::PlayerQueued => "player is already in the quick-match queue",
            Self::NotQueued => "player is not in the quick-match queue",
            Self::CodeSpaceExhausted => "no free 4-letter room codes remain",
        };
        f.write_str(msg)
    }
}

impl std::error::Error for MatchmakerError {}

pub(crate) fn validate_max_players(max_players: u8) -> Result<u8, MatchmakerError> {
    if (MIN_PLAYERS..=MAX_PLAYERS).contains(&max_players) {
        Ok(max_players)
    } else {
        Err(MatchmakerError::InvalidPlayerCount)
    }
}
