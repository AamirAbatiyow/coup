use serde::{Deserialize, Serialize};

pub const COPIES_PER_ROLE: u8 = 3;
pub const CARD_COUNT: usize = 15;
pub const DEFAULT_BANK: u32 = 50;
pub const STARTING_INFLUENCE: usize = 2;
pub const COUP_COST: u32 = 7;
pub const ASSASSINATE_COST: u32 = 3;
pub const MUST_COUP_COINS: u32 = 10;
pub const MIN_PLAYERS: usize = 2;
pub const MAX_PLAYERS: usize = 6;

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

    pub fn index(self) -> usize {
        match self {
            Role::Duke => 0,
            Role::Assassin => 1,
            Role::Captain => 2,
            Role::Ambassador => 3,
            Role::Contessa => 4,
        }
    }

    pub fn from_index(index: u8) -> Option<Self> {
        Self::ALL.get(index as usize).copied()
    }

    pub fn name(self) -> &'static str {
        match self {
            Role::Duke => "Duke",
            Role::Assassin => "Assassin",
            Role::Captain => "Captain",
            Role::Ambassador => "Ambassador",
            Role::Contessa => "Contessa",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PlayerId(pub u8);

impl PlayerId {
    pub fn idx(self) -> usize {
        self.0 as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Card {
    pub id: u8,
    pub role: Role,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Player {
    pub id: PlayerId,
    pub name: String,
    pub coins: u32,
    pub influences: Vec<Card>,
    pub revealed: Vec<Card>,
}

impl Player {
    pub fn alive(&self) -> bool {
        !self.influences.is_empty()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Action {
    Income,
    ForeignAid,
    Coup { target: PlayerId },
    Tax,
    Assassinate { target: PlayerId },
    Steal { target: PlayerId },
    Exchange,
}

impl Action {
    pub fn claimed_role(&self) -> Option<Role> {
        match self {
            Action::Tax => Some(Role::Duke),
            Action::Assassinate { .. } => Some(Role::Assassin),
            Action::Steal { .. } => Some(Role::Captain),
            Action::Exchange => Some(Role::Ambassador),
            Action::Income | Action::ForeignAid | Action::Coup { .. } => None,
        }
    }

    pub fn target(&self) -> Option<PlayerId> {
        match self {
            Action::Coup { target } | Action::Assassinate { target } | Action::Steal { target } => {
                Some(*target)
            }
            _ => None,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Action::Income => "Income",
            Action::ForeignAid => "Foreign Aid",
            Action::Coup { .. } => "Coup",
            Action::Tax => "Tax",
            Action::Assassinate { .. } => "Assassinate",
            Action::Steal { .. } => "Steal",
            Action::Exchange => "Exchange",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChallengeSource {
    Action,
    Block,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Continuation {
    EndTurn,
    OpenBlockOrResolve { action: Action, actor: PlayerId },
    ResolveAction { action: Action, actor: PlayerId },
    CancelAction { action: Action, actor: PlayerId },
    BlockSucceeded,
    AfterFailedBlockChallenge { action: Action, actor: PlayerId },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Phase {
    AwaitAction {
        actor: PlayerId,
    },
    AwaitActionChallenge {
        actor: PlayerId,
        action: Action,
        claimed_role: Role,
        pending: Vec<PlayerId>,
    },
    AwaitProve {
        claimant: PlayerId,
        challenger: PlayerId,
        claimed_role: Role,
        source: ChallengeSource,
        action: Action,
        actor: PlayerId,
    },
    AwaitBlock {
        actor: PlayerId,
        action: Action,
        pending: Vec<PlayerId>,
    },
    AwaitBlockChallenge {
        actor: PlayerId,
        action: Action,
        blocker: PlayerId,
        claimed_role: Role,
        pending: Vec<PlayerId>,
    },
    AwaitLoseInfluence {
        actor: PlayerId,
        player: PlayerId,
        then: Continuation,
    },
    AwaitExchange {
        actor: PlayerId,
        drawn: Vec<Card>,
    },
    GameOver {
        winner: PlayerId,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Command {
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
    ReturnCards { i: u8, j: u8 },
}

impl Command {
    pub fn as_action(&self) -> Option<Action> {
        match self {
            Command::Income => Some(Action::Income),
            Command::ForeignAid => Some(Action::ForeignAid),
            Command::Coup { target } => Some(Action::Coup { target: *target }),
            Command::Tax => Some(Action::Tax),
            Command::Assassinate { target } => Some(Action::Assassinate { target: *target }),
            Command::Steal { target } => Some(Action::Steal { target: *target }),
            Command::Exchange => Some(Action::Exchange),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecordedMove {
    pub player: PlayerId,
    pub command: Command,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    GameOver,
    UnknownPlayer,
    Eliminated,
    WrongPhase,
    NotActor,
    MustCoup,
    InsufficientCoins,
    InvalidTarget,
    CannotTargetSelf,
    AlreadyResponded,
    CannotChallengeSelf,
    InvalidBlockRole,
    NotEligibleToBlock,
    CannotProve,
    InvalidInfluenceIndex,
    InvalidReturnCards,
    InvalidSetup,
    BadReplay,
    IllegalMove,
    Truncated,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for Error {}

pub fn legal_block_roles(action: &Action) -> &'static [Role] {
    match action {
        Action::ForeignAid => &[Role::Duke],
        Action::Steal { .. } => &[Role::Captain, Role::Ambassador],
        Action::Assassinate { .. } => &[Role::Contessa],
        _ => &[],
    }
}

pub fn is_blockable(action: &Action) -> bool {
    !legal_block_roles(action).is_empty()
}
