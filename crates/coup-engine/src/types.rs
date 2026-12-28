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
pub const DEFAULT_BANK: i32 = 50;
pub const STARTING_INFLUENCE: usize = 2;
pub const COUP_COST: i32 = 7;
pub const ASSASSINATE_COST: i32 = 3;
pub const MUST_COUP_COINS: i32 = 10;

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
            Role::Duke => "duke",
            Role::Assassin => "assassin",
            Role::Captain => "captain",
            Role::Ambassador => "ambassador",
            Role::Contessa => "contessa",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Role::Duke => "Duke",
            Role::Assassin => "Assassin",
            Role::Captain => "Captain",
            Role::Ambassador => "Ambassador",
            Role::Contessa => "Contessa",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Card {
    pub id: String,
    pub role: Role,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerState {
    pub id: String,
    pub coins: i32,
    pub influences: Vec<Card>,
    pub revealed: Vec<Card>,
}

impl PlayerState {
    pub fn alive(&self) -> bool {
        !self.influences.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Action {
    Income,
    ForeignAid,
    Coup { target: String },
    Tax,
    Assassinate { target: String },
    Steal { target: String },
    Exchange,
}

impl Action {
    pub fn kind(&self) -> &'static str {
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

    pub fn target(&self) -> Option<&str> {
        match self {
            Action::Coup { target } | Action::Assassinate { target } | Action::Steal { target } => {
                Some(target)
            }
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChallengeSource {
    Action,
    Block,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Continuation {
    EndTurn,
    OpenBlockOrResolve { action: Action, actor: String },
    ResolveAction { action: Action, actor: String },
    CancelAction { action: Action, actor: String },
    BlockSucceeded,
    AfterFailedBlockChallenge { action: Action, actor: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    AwaitAction {
        actor: String,
    },
    AwaitActionChallenge {
        actor: String,
        action: Action,
        claimed_role: Role,
        pending: Vec<String>,
    },
    AwaitProve {
        claimant: String,
        challenger: String,
        claimed_role: Role,
        source: ChallengeSource,
        action: Action,
        actor: String,
    },
    AwaitBlock {
        actor: String,
        action: Action,
        pending: Vec<String>,
    },
    AwaitBlockChallenge {
        actor: String,
        action: Action,
        blocker: String,
        claimed_role: Role,
        pending: Vec<String>,
    },
    AwaitLoseInfluence {
        actor: String,
        player: String,
        then: Continuation,
    },
    AwaitExchange {
        actor: String,
        drawn: Vec<Card>,
    },
    GameOver {
        winner: String,
    },
}

impl Phase {
    pub fn kind(&self) -> &'static str {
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
    pub treasury: i32,
    pub bank: i32,
    pub phase: Phase,
    pub actor: String,
    pub turn: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Command {
    Income,
    ForeignAid,
    Coup { target: String },
    Tax,
    Assassinate { target: String },
    Steal { target: String },
    Exchange,
    Challenge,
    Pass,
    Block { role: Role },
    Prove {
        #[serde(rename = "influenceIndex")]
        influence_index: usize,
    },
    Concede,
    Reveal {
        #[serde(rename = "influenceIndex")]
        influence_index: usize,
    },
    ReturnCards {
        #[serde(rename = "cardIds")]
        card_ids: [String; 2],
    },
}

impl Command {
    pub fn kind(&self) -> &'static str {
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ApplyResult {
    Ok(GameState),
    Err(EngineError),
}

impl ApplyResult {
    pub fn ok(state: GameState) -> Self {
        ApplyResult::Ok(state)
    }

    pub fn err(code: ErrorCode, message: impl Into<String>) -> Self {
        ApplyResult::Err(EngineError {
            code,
            message: message.into(),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LegalMove {
    #[serde(rename = "playerId")]
    pub player_id: String,
    pub command: Command,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "visibility", rename_all = "camelCase")]
pub enum ProjectedCard {
    Visible { id: String, role: Role },
    Hidden,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ProjectedPlayer {
    pub id: String,
    pub coins: i32,
    #[serde(rename = "influenceCount")]
    pub influence_count: usize,
    pub influences: Vec<ProjectedCard>,
    pub revealed: Vec<PublicCard>,
    pub eliminated: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublicCard {
    pub id: String,
    pub role: Role,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProjectedPhase {
    Public(Phase),
    Exchange {
        actor: String,
        drawn: Vec<ProjectedCard>,
        drawn_count: usize,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectedState {
    pub players: Vec<ProjectedPlayer>,
    pub deck_count: usize,
    pub treasury: i32,
    pub bank: i32,
    pub phase: ProjectedPhase,
    pub actor: String,
    pub turn: u32,
}

#[derive(Clone, Debug)]
pub struct GameSetupPlayer {
    pub id: String,
    pub coins: i32,
    pub influences: Vec<Role>,
    pub revealed: Vec<Role>,
}

#[derive(Clone, Debug)]
pub struct GameSetup {
    pub players: Vec<GameSetupPlayer>,
    pub deck: Vec<Role>,
    pub treasury: i32,
    pub actor: String,
    pub bank: Option<i32>,
}

pub fn is_player_id(value: &str) -> bool {
    !value.is_empty()
}

pub fn standard_deck() -> Vec<Card> {
    let mut cards = Vec::with_capacity(CARD_COUNT);
    let mut n = 0;
    for role in ROLES {
        for _ in 0..COPIES_PER_ROLE {
            cards.push(Card {
                id: format!("card-{n}"),
                role,
            });
            n += 1;
        }
    }
    cards
}

pub fn cards_from_roles(roles: &[Role], start_index: usize) -> (Vec<Card>, usize) {
    let mut cards = Vec::with_capacity(roles.len());
    let mut n = start_index;
    for role in roles {
        cards.push(Card {
            id: format!("card-{n}"),
            role: *role,
        });
        n += 1;
    }
    (cards, n)
}

pub fn role_counts(cards: &[Card]) -> [usize; 5] {
    let mut counts = [0usize; 5];
    for card in cards {
        counts[role_index(card.role)] += 1;
    }
    counts
}

pub fn role_index(role: Role) -> usize {
    match role {
        Role::Duke => 0,
        Role::Assassin => 1,
        Role::Captain => 2,
        Role::Ambassador => 3,
        Role::Contessa => 4,
    }
}
