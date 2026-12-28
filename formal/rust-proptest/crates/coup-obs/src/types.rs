use std::fmt;

pub const ROLES: [Role; 5] = [
    Role::Duke,
    Role::Assassin,
    Role::Captain,
    Role::Ambassador,
    Role::Contessa,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Role {
    Duke,
    Assassin,
    Captain,
    Ambassador,
    Contessa,
}

impl Role {
    pub fn index(self) -> usize {
        match self {
            Role::Duke => 0,
            Role::Assassin => 1,
            Role::Captain => 2,
            Role::Ambassador => 3,
            Role::Contessa => 4,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Role::Duke => "duke",
            Role::Assassin => "assassin",
            Role::Captain => "captain",
            Role::Ambassador => "ambassador",
            Role::Contessa => "contessa",
        }
    }
}

impl fmt::Display for Role {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PlayerId(pub u8);

impl PlayerId {
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

impl fmt::Display for PlayerId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "P{}", self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Card {
    pub id: u8,
    pub role: Role,
}

impl Card {
    pub fn id_str(self) -> String {
        format!("card-{}", self.id)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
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

#[derive(Clone, Debug, PartialEq, Eq)]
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
    pub fn kind(&self) -> ActionKind {
        match self {
            Action::Income => ActionKind::Income,
            Action::ForeignAid => ActionKind::ForeignAid,
            Action::Coup { .. } => ActionKind::Coup,
            Action::Tax => ActionKind::Tax,
            Action::Assassinate { .. } => ActionKind::Assassinate,
            Action::Steal { .. } => ActionKind::Steal,
            Action::Exchange => ActionKind::Exchange,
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ActionKind {
    Income,
    ForeignAid,
    Coup,
    Tax,
    Assassinate,
    Steal,
    Exchange,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChallengeSource {
    Action,
    Block,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Continuation {
    EndTurn,
    OpenBlockOrResolve { action: Action, actor: PlayerId },
    ResolveAction { action: Action, actor: PlayerId },
    CancelAction { action: Action, actor: PlayerId },
    BlockSucceeded,
    AfterFailedBlockChallenge { action: Action, actor: PlayerId },
}

#[derive(Clone, Debug, PartialEq, Eq)]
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

impl Phase {
    pub fn kind_name(&self) -> &'static str {
        match self {
            Phase::AwaitAction { .. } => "awaitAction",
            Phase::AwaitActionChallenge { .. } => "awaitActionChallenge",
            Phase::AwaitProve { .. } => "awaitProve",
            Phase::AwaitBlock { .. } => "awaitBlock",
            Phase::AwaitBlockChallenge { .. } => "awaitBlockChallenge",
            Phase::AwaitLoseInfluence { .. } => "awaitLoseInfluence",
            Phase::AwaitExchange { .. } => "awaitExchange",
            Phase::GameOver { .. } => "gameOver",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameState {
    pub players: Vec<PlayerState>,
    pub deck: Vec<Card>,
    pub treasury: u32,
    pub bank: u32,
    pub phase: Phase,
    pub actor: PlayerId,
    pub turn: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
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
    ReturnCards { card_ids: [u8; 2] },
}

impl Command {
    pub fn kind_name(&self) -> &'static str {
        match self {
            Command::Income => "income",
            Command::ForeignAid => "foreignAid",
            Command::Coup { .. } => "coup",
            Command::Tax => "tax",
            Command::Assassinate { .. } => "assassinate",
            Command::Steal { .. } => "steal",
            Command::Exchange => "exchange",
            Command::Challenge => "challenge",
            Command::Pass => "pass",
            Command::Block { .. } => "block",
            Command::Prove { .. } => "prove",
            Command::Concede => "concede",
            Command::Reveal { .. } => "reveal",
            Command::ReturnCards { .. } => "returnCards",
        }
    }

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
}

impl ErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            ErrorCode::GameOver => "gameOver",
            ErrorCode::UnknownPlayer => "unknownPlayer",
            ErrorCode::Eliminated => "eliminated",
            ErrorCode::WrongPhase => "wrongPhase",
            ErrorCode::NotActor => "notActor",
            ErrorCode::MustCoup => "mustCoup",
            ErrorCode::InsufficientCoins => "insufficientCoins",
            ErrorCode::InvalidTarget => "invalidTarget",
            ErrorCode::CannotTargetSelf => "cannotTargetSelf",
            ErrorCode::AlreadyResponded => "alreadyResponded",
            ErrorCode::CannotChallengeSelf => "cannotChallengeSelf",
            ErrorCode::InvalidBlockRole => "invalidBlockRole",
            ErrorCode::NotEligibleToBlock => "notEligibleToBlock",
            ErrorCode::CannotProve => "cannotProve",
            ErrorCode::InvalidInfluenceIndex => "invalidInfluenceIndex",
            ErrorCode::InvalidReturnCards => "invalidReturnCards",
            ErrorCode::InvalidSetup => "invalidSetup",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EngineError {
    pub code: ErrorCode,
    pub message: String,
}

pub type ApplyResult = Result<GameState, EngineError>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LegalMove {
    pub player_id: PlayerId,
    pub command: Command,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Setup {
    pub player_count: u8,
    pub seed: u32,
    pub start_index: u8,
}

impl Setup {
    pub fn player_ids(&self) -> Vec<PlayerId> {
        (0..self.player_count).map(PlayerId).collect()
    }

    pub fn starting_player(&self) -> PlayerId {
        PlayerId(self.start_index)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub player: PlayerId,
    pub command: Command,
}

#[derive(Clone, Debug)]
pub struct World {
    pub setup: Setup,
    pub state: GameState,
    pub rng: crate::rng::Rng,
}

impl PartialEq for World {
    fn eq(&self, other: &Self) -> bool {
        self.setup == other.setup && self.state == other.state && self.rng == other.rng
    }
}

impl Eq for World {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProjectedCard {
    Visible(Card),
    Hidden,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectedPlayer {
    pub id: PlayerId,
    pub coins: u32,
    pub influence_count: usize,
    pub influences: Vec<ProjectedCard>,
    pub revealed: Vec<Card>,
    pub eliminated: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectedState {
    pub players: Vec<ProjectedPlayer>,
    pub deck_count: usize,
    pub treasury: u32,
    pub bank: u32,
    pub phase: Phase,
    pub exchange_drawn_visible: bool,
    pub actor: PlayerId,
    pub turn: u32,
}

pub fn err(code: ErrorCode, message: impl Into<String>) -> EngineError {
    EngineError {
        code,
        message: message.into(),
    }
}

pub fn is_alive(player: &PlayerState) -> bool {
    player.is_alive()
}
