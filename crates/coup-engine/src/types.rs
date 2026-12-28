use serde::{Deserialize, Serialize};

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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PlayerId(pub u8);

impl PlayerId {
    pub fn index(self) -> usize {
        self.0 as usize
    }

    pub fn wire(self) -> String {
        format!("p{}", self.0)
    }

    pub fn parse(raw: &str) -> Option<Self> {
        let rest = raw.strip_prefix('p')?;
        let n: u8 = rest.parse().ok()?;
        if n < 6 {
            Some(PlayerId(n))
        } else {
            None
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Card {
    pub role: Role,
    pub revealed: bool,
}

impl Card {
    pub fn hidden(role: Role) -> Self {
        Self {
            role,
            revealed: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Player {
    pub id: PlayerId,
    pub coins: u8,
    pub cards: Vec<Card>,
}

impl Player {
    pub fn live_count(&self) -> usize {
        self.cards.iter().filter(|c| !c.revealed).count()
    }

    pub fn alive(&self) -> bool {
        self.live_count() > 0
    }

    pub fn revealed_roles(&self) -> Vec<Role> {
        self.cards
            .iter()
            .filter(|c| c.revealed)
            .map(|c| c.role)
            .collect()
    }

    pub fn hidden_roles(&self) -> Vec<Role> {
        self.cards
            .iter()
            .filter(|c| !c.revealed)
            .map(|c| c.role)
            .collect()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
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
    pub fn claim(&self) -> Option<Role> {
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

    pub fn cost(&self) -> u8 {
        match self {
            Action::Coup { .. } => 7,
            Action::Assassinate { .. } => 3,
            _ => 0,
        }
    }

    pub fn blockable(&self) -> bool {
        matches!(
            self,
            Action::ForeignAid | Action::Steal { .. } | Action::Assassinate { .. }
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Command {
    Act { action: Action },
    Pass,
    Challenge,
    Block { claim: Role },
    Prove { card_index: usize },
    Concede,
    LoseInfluence { card_index: usize },
    ExchangeKeep { keep: Vec<usize> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GameError {
    WrongPhase,
    NotYourTurn,
    NotEligible,
    IllegalAction,
    BadTarget,
    InsufficientCoins,
    MustCoup,
    BadCard,
    AlreadyResponded,
    GameOver,
}

impl GameError {
    pub fn code(&self) -> &'static str {
        match self {
            GameError::WrongPhase => "wrong_phase",
            GameError::NotYourTurn => "not_your_turn",
            GameError::NotEligible => "not_eligible",
            GameError::IllegalAction => "illegal_action",
            GameError::BadTarget => "bad_target",
            GameError::InsufficientCoins => "insufficient_coins",
            GameError::MustCoup => "must_coup",
            GameError::BadCard => "bad_card",
            GameError::AlreadyResponded => "already_responded",
            GameError::GameOver => "game_over",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClaimSource {
    Action,
    Block,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AfterLoss {
    NextTurn { actor: PlayerId },
    CancelAction { actor: PlayerId, refund: u8 },
    ContinueAction { actor: PlayerId, action: Action },
    ResolveAction { actor: PlayerId, action: Action },
    BlockHolds { actor: PlayerId },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    AwaitAction {
        actor: PlayerId,
    },
    AwaitActionChallenge {
        actor: PlayerId,
        action: Action,
        claim: Role,
        pending: Vec<PlayerId>,
    },
    AwaitProve {
        claimant: PlayerId,
        claim: Role,
        challenger: PlayerId,
        source: ClaimSource,
        actor: PlayerId,
        action: Action,
        blocker: Option<PlayerId>,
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
        claim: Role,
        pending: Vec<PlayerId>,
    },
    AwaitLoseInfluence {
        player: PlayerId,
        then: AfterLoss,
    },
    AwaitExchange {
        actor: PlayerId,
        pool: Vec<Role>,
        keep: usize,
    },
    GameOver {
        winner: PlayerId,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Acted {
        actor: PlayerId,
        action: Action,
    },
    Challenged {
        challenger: PlayerId,
        claimant: PlayerId,
    },
    Passed {
        player: PlayerId,
    },
    Blocked {
        blocker: PlayerId,
        claim: Role,
    },
    Proved {
        claimant: PlayerId,
        role: Role,
    },
    Conceded {
        claimant: PlayerId,
    },
    LostInfluence {
        player: PlayerId,
        role: Role,
    },
    Exchanged {
        actor: PlayerId,
    },
    Won {
        winner: PlayerId,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicPlayer {
    pub id: String,
    pub coins: u8,
    pub influence: usize,
    pub revealed: Vec<Role>,
    pub alive: bool,
}
