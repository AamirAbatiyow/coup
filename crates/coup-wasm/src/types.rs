use serde::{Deserialize, Serialize};

pub const ROLES: [Role; 5] = [
    Role::Duke,
    Role::Assassin,
    Role::Captain,
    Role::Ambassador,
    Role::Contessa,
];
pub const COPIES_PER_ROLE: usize = 3;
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
    pub fn as_str(self) -> &'static str {
        match self {
            Role::Duke => "Duke",
            Role::Assassin => "Assassin",
            Role::Captain => "Captain",
            Role::Ambassador => "Ambassador",
            Role::Contessa => "Contessa",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PlayerId(pub String);

impl PlayerId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for PlayerId {
    fn from(value: &str) -> Self {
        Self(value.to_string())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CardId(pub String);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub id: CardId,
    pub role: Role,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerState {
    pub id: PlayerId,
    pub coins: u32,
    pub influences: Vec<Card>,
    pub revealed: Vec<Card>,
}

impl PlayerState {
    pub fn is_alive(&self) -> bool {
        !self.influences.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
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
    pub fn kind_name(&self) -> &'static str {
        match self {
            Action::Income => "income",
            Action::ForeignAid => "foreignAid",
            Action::Coup { .. } => "coup",
            Action::Tax => "tax",
            Action::Assassinate { .. } => "assassinate",
            Action::Steal { .. } => "steal",
            Action::Exchange => "exchange",
        }
    }

    pub fn target(&self) -> Option<&PlayerId> {
        match self {
            Action::Coup { target } | Action::Assassinate { target } | Action::Steal { target } => {
                Some(target)
            }
            _ => None,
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

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameState {
    pub players: Vec<PlayerState>,
    pub deck: Vec<Card>,
    pub treasury: u32,
    pub bank: u32,
    pub phase: Phase,
    pub actor: PlayerId,
    pub turn: u32,
    pub rng_state: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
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
    Prove { influence_index: usize },
    Concede,
    Reveal { influence_index: usize },
    ReturnCards { card_ids: [CardId; 2] },
}

impl Command {
    pub fn as_action(&self) -> Option<Action> {
        match self {
            Command::Income => Some(Action::Income),
            Command::ForeignAid => Some(Action::ForeignAid),
            Command::Coup { target } => Some(Action::Coup {
                target: target.clone(),
            }),
            Command::Tax => Some(Action::Tax),
            Command::Assassinate { target } => Some(Action::Assassinate {
                target: target.clone(),
            }),
            Command::Steal { target } => Some(Action::Steal {
                target: target.clone(),
            }),
            Command::Exchange => Some(Action::Exchange),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LegalMove {
    pub player_id: PlayerId,
    pub command: Command,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ErrorCode {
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
    HiddenInfluences,
    ParseError,
    IllegalMove,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineError {
    pub code: ErrorCode,
    pub message: String,
}

impl EngineError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyOk {
    pub ok: bool,
    pub state: GameState,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyErr {
    pub ok: bool,
    pub error: EngineError,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ApplyResult {
    Ok(GameState),
    Err(EngineError),
}

impl ApplyResult {
    pub fn ok(state: GameState) -> Self {
        Self::Ok(state)
    }

    pub fn err(code: ErrorCode, message: impl Into<String>) -> Self {
        Self::Err(EngineError::new(code, message))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidateOk {
    pub ok: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "visibility", rename_all = "camelCase")]
pub enum ProjectedCard {
    Visible { id: CardId, role: Role },
    Hidden,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectedPlayer {
    pub id: PlayerId,
    pub coins: u32,
    pub influence_count: usize,
    pub influences: Vec<ProjectedCard>,
    pub revealed: Vec<Card>,
    pub eliminated: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ProjectedPhase {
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
        drawn: Vec<ProjectedCard>,
        drawn_count: usize,
    },
    GameOver {
        winner: PlayerId,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectedState {
    pub players: Vec<ProjectedPlayer>,
    pub deck_count: usize,
    pub treasury: u32,
    pub bank: u32,
    pub phase: ProjectedPhase,
    pub actor: PlayerId,
    pub turn: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VisibleHand {
    pub influences: Vec<Card>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TablePlayer {
    pub id: PlayerId,
    pub coins: u32,
    pub influences: Option<Vec<Card>>,
    pub influence_count: usize,
    pub revealed: Vec<Card>,
}

impl TablePlayer {
    pub fn is_alive(&self) -> bool {
        self.influence_count > 0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TablePhase {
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
        drawn: Option<Vec<Card>>,
        drawn_count: usize,
    },
    GameOver {
        winner: PlayerId,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableView {
    pub players: Vec<TablePlayer>,
    pub phase: TablePhase,
    pub actor: PlayerId,
}

pub fn claimed_role_for_action(action: &Action) -> Option<Role> {
    match action {
        Action::Tax => Some(Role::Duke),
        Action::Assassinate { .. } => Some(Role::Assassin),
        Action::Steal { .. } => Some(Role::Captain),
        Action::Exchange => Some(Role::Ambassador),
        Action::Income | Action::ForeignAid | Action::Coup { .. } => None,
    }
}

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
