use serde::{Deserialize, Serialize};

use crate::error::ProtoError;

/// Seat index. Coup tables have 2 to 6 players.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PlayerId(pub u8);

impl PlayerId {
    pub fn new(id: u8) -> Result<Self, ProtoError> {
        if id < 6 {
            Ok(Self(id))
        } else {
            Err(ProtoError::InvalidPlayer(id))
        }
    }

    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// Influence card identity. The 15-card Coup deck uses ids 0..15.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CardId(pub u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Role {
    Duke,
    Assassin,
    Captain,
    Ambassador,
    Contessa,
}

impl Role {
    pub const ALL: [Role; 5] = [
        Role::Duke,
        Role::Assassin,
        Role::Captain,
        Role::Ambassador,
        Role::Contessa,
    ];
}

/// A card as one viewer is allowed to see it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VisibleCard {
    Hidden,
    Known { id: CardId, role: Role },
}

impl VisibleCard {
    pub fn is_hidden(self) -> bool {
        matches!(self, VisibleCard::Hidden)
    }

    pub fn known_role(self) -> Option<Role> {
        match self {
            VisibleCard::Hidden => None,
            VisibleCard::Known { role, .. } => Some(role),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ActionView {
    Income,
    ForeignAid,
    Coup { target: PlayerId },
    Tax,
    Assassinate { target: PlayerId },
    Steal { target: PlayerId },
    Exchange,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChallengeSource {
    Action,
    Block,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PhaseView {
    AwaitAction {
        actor: PlayerId,
    },
    AwaitActionChallenge {
        actor: PlayerId,
        action: ActionView,
        claimed_role: Role,
        pending: Vec<PlayerId>,
    },
    AwaitProve {
        claimant: PlayerId,
        challenger: PlayerId,
        claimed_role: Role,
        source: ChallengeSource,
        action: ActionView,
        actor: PlayerId,
    },
    AwaitBlock {
        actor: PlayerId,
        action: ActionView,
        pending: Vec<PlayerId>,
    },
    AwaitBlockChallenge {
        actor: PlayerId,
        action: ActionView,
        blocker: PlayerId,
        claimed_role: Role,
        pending: Vec<PlayerId>,
    },
    AwaitLoseInfluence {
        actor: PlayerId,
        player: PlayerId,
    },
    AwaitExchange {
        actor: PlayerId,
        drawn: Vec<VisibleCard>,
        drawn_count: u8,
    },
    GameOver {
        winner: PlayerId,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerView {
    pub id: PlayerId,
    pub coins: u8,
    pub influences: Vec<VisibleCard>,
    pub revealed: Vec<VisibleCard>,
    pub eliminated: bool,
}

/// Player-scoped table state. Hidden cards never carry a role or id.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TableView {
    pub viewer: PlayerId,
    pub players: Vec<PlayerView>,
    pub deck_count: u8,
    pub treasury: u8,
    pub bank: u16,
    pub phase: PhaseView,
    pub actor: PlayerId,
    pub turn: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EventView {
    GameStarted { players: u8 },
    ActionDeclared { actor: PlayerId, action: ActionView },
    Challenge { challenger: PlayerId },
    Block { blocker: PlayerId, role: Role },
    Pass { player: PlayerId },
    Prove { claimant: PlayerId, role: Role },
    Concede { claimant: PlayerId },
    Reveal { player: PlayerId, role: Role },
    Coins { player: PlayerId, coins: u8 },
    Exchange { player: PlayerId },
    Turn { actor: PlayerId, turn: u16 },
    GameOver { winner: PlayerId },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CommandView {
    Income,
    ForeignAid,
    Coup { target: PlayerId },
    Tax,
    Assassinate { target: PlayerId },
    Steal { target: PlayerId },
    Exchange,
    Challenge,
    Pass,
    Block { role: Role },
    Prove { influence_index: u8 },
    Concede,
    Reveal { influence_index: u8 },
    ReturnCards { card_ids: [CardId; 2] },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Codec {
    Json = 0,
    Postcard = 1,
}

impl Codec {
    pub fn from_u8(value: u8) -> Result<Self, ProtoError> {
        match value {
            0 => Ok(Codec::Json),
            1 => Ok(Codec::Postcard),
            other => Err(ProtoError::UnknownCodec(other)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FrameKind {
    Hello = 1,
    HelloAck = 2,
    Snapshot = 3,
    Delta = 4,
    Command = 5,
    Ack = 6,
    Resync = 7,
    Error = 8,
}

impl FrameKind {
    pub fn from_u8(value: u8) -> Result<Self, ProtoError> {
        match value {
            1 => Ok(FrameKind::Hello),
            2 => Ok(FrameKind::HelloAck),
            3 => Ok(FrameKind::Snapshot),
            4 => Ok(FrameKind::Delta),
            5 => Ok(FrameKind::Command),
            6 => Ok(FrameKind::Ack),
            7 => Ok(FrameKind::Resync),
            8 => Ok(FrameKind::Error),
            other => Err(ProtoError::UnknownKind(other)),
        }
    }
}

/// Monotonic per-viewer sequence. Snapshot and each later delta consume one seq.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Seq(pub u32);

impl Seq {
    pub const ZERO: Seq = Seq(0);

    pub fn next(self) -> Seq {
        Seq(self.0.saturating_add(1))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Hello {
    pub protocol_version: u8,
    pub preferred_codec: Codec,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HelloAck {
    pub protocol_version: u8,
    pub codec: Codec,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandMsg {
    pub command_id: u32,
    pub command: CommandView,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AckMsg {
    pub seq: Seq,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResyncMsg {
    pub last_seq: Seq,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorMsg {
    pub code: String,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Patch {
    Players {
        players: Vec<PlayerView>,
    },
    PlayerCoins {
        player: PlayerId,
        coins: u8,
    },
    PlayerInfluences {
        player: PlayerId,
        influences: Vec<VisibleCard>,
    },
    PlayerRevealed {
        player: PlayerId,
        revealed: Vec<VisibleCard>,
    },
    PlayerEliminated {
        player: PlayerId,
        eliminated: bool,
    },
    DeckCount {
        deck_count: u8,
    },
    Treasury {
        treasury: u8,
    },
    Bank {
        bank: u16,
    },
    Phase {
        phase: PhaseView,
    },
    Actor {
        actor: PlayerId,
    },
    Turn {
        turn: u16,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeltaBody {
    pub base_seq: Seq,
    pub patches: Vec<Patch>,
    pub events: Vec<EventView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotBody {
    pub view: TableView,
    pub events: Vec<EventView>,
}

/// Decoded payload keyed by frame kind. Callers match on this after decode.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Payload {
    Hello(Hello),
    HelloAck(HelloAck),
    Snapshot(SnapshotBody),
    Delta(DeltaBody),
    Command(CommandMsg),
    Ack(AckMsg),
    Resync(ResyncMsg),
    Error(ErrorMsg),
}
