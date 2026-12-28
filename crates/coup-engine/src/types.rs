use serde::{Deserialize, Serialize};

pub const MAX_PLAYERS: usize = 6;
pub const DECK_SIZE: usize = 15;
pub const BANK_TOTAL: u8 = 50;
pub const MAX_COMMANDS: usize = 32;
pub const COPIES_PER_ROLE: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PlayerId(u8);

impl PlayerId {
    pub const fn from_index(index: u8) -> Self {
        Self(index)
    }

    pub const fn index(self) -> usize {
        self.0 as usize
    }

    pub const fn get(self) -> u8 {
        self.0
    }

    pub const fn bit(self) -> u8 {
        1 << self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CardId(u8);

impl CardId {
    pub const fn from_index(index: u8) -> Self {
        Self(index)
    }

    pub const fn get(self) -> u8 {
        self.0
    }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Role {
    Duke = 0,
    Assassin = 1,
    Captain = 2,
    Ambassador = 3,
    Contessa = 4,
}

impl Role {
    pub const ALL: [Role; 5] = [
        Role::Duke,
        Role::Assassin,
        Role::Captain,
        Role::Ambassador,
        Role::Contessa,
    ];

    pub const fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Card {
    pub id: CardId,
    pub role: Role,
    pub revealed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Player {
    pub coins: u8,
    pub cards: [Option<Card>; 2],
}

impl Player {
    pub const EMPTY: Self = Self {
        coins: 0,
        cards: [None, None],
    };

    pub fn hidden_count(self) -> u8 {
        self.cards
            .iter()
            .filter(|slot| matches!(slot, Some(card) if !card.revealed))
            .count() as u8
    }

    pub fn alive(self) -> bool {
        self.hidden_count() > 0
    }

    pub fn hidden_role(self, slot: u8) -> Option<Role> {
        match self.cards.get(slot as usize).copied().flatten() {
            Some(card) if !card.revealed => Some(card.role),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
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
    pub const fn claimed_role(self) -> Option<Role> {
        match self {
            Action::Tax => Some(Role::Duke),
            Action::Assassinate { .. } => Some(Role::Assassin),
            Action::Steal { .. } => Some(Role::Captain),
            Action::Exchange => Some(Role::Ambassador),
            Action::Income | Action::ForeignAid | Action::Coup { .. } => None,
        }
    }

    pub const fn target(self) -> Option<PlayerId> {
        match self {
            Action::Coup { target } | Action::Assassinate { target } | Action::Steal { target } => {
                Some(target)
            }
            _ => None,
        }
    }

    pub const fn can_be_blocked(self) -> bool {
        matches!(
            self,
            Action::ForeignAid | Action::Assassinate { .. } | Action::Steal { .. }
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Act(Action),
    Pass,
    Challenge,
    Block(Role),
    Prove { slot: u8 },
    Concede,
    Reveal { slot: u8 },
    ExchangeReturn { first: u8, second: u8 },
}

#[derive(Clone, Copy, Debug)]
pub struct CommandBuf {
    pub items: [Command; MAX_COMMANDS],
    pub len: u8,
}

impl CommandBuf {
    pub const fn new() -> Self {
        Self {
            items: [Command::Pass; MAX_COMMANDS],
            len: 0,
        }
    }

    pub fn as_slice(&self) -> &[Command] {
        &self.items[..self.len as usize]
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub(crate) fn push(&mut self, command: Command) {
        let i = self.len as usize;
        self.items[i] = command;
        self.len += 1;
    }
}

impl Default for CommandBuf {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Claim {
    Action {
        actor: PlayerId,
        action: Action,
        role: Role,
    },
    Block {
        actor: PlayerId,
        action: Action,
        blocker: PlayerId,
        role: Role,
    },
}

impl Claim {
    pub const fn claimant(self) -> PlayerId {
        match self {
            Claim::Action { actor, .. } => actor,
            Claim::Block { blocker, .. } => blocker,
        }
    }

    pub const fn role(self) -> Role {
        match self {
            Claim::Action { role, .. } | Claim::Block { role, .. } => role,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AfterReveal {
    NextTurn,
    ActionFailedRefund,
    AfterActionProven,
    BlockSucceeded,
    AfterBlockFailed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    AwaitAction,
    AwaitChallenge { claim: Claim, pending: u8 },
    AwaitProve { claim: Claim, challenger: PlayerId },
    AwaitBlock { pending: u8 },
    AwaitReveal { player: PlayerId, next: AfterReveal },
    AwaitExchange { drawn: [Card; 2] },
    GameOver { winner: PlayerId },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameState {
    pub player_count: u8,
    pub players: [Player; MAX_PLAYERS],
    pub deck: [Card; DECK_SIZE],
    pub deck_len: u8,
    pub treasury: u8,
    pub current: PlayerId,
    pub pending_action: Option<Action>,
    pub assassinate_paid: bool,
    pub phase: Phase,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngineError {
    InvalidPlayerCount,
    InvalidPlayer,
    GameAlreadyOver,
    WrongPhase,
    NotYourTurn,
    PlayerEliminated,
    MustCoup,
    InsufficientCoins,
    InvalidTarget,
    IllegalAction,
    NotEligible,
    AlreadyResponded,
    IllegalBlock,
    InvalidSlot,
    CannotProve,
    InvalidExchange,
    InvalidDeck,
    InvariantBroken,
}

pub fn all_roles_deck() -> [Card; DECK_SIZE] {
    let mut deck = [Card {
        id: CardId::from_index(0),
        role: Role::Duke,
        revealed: false,
    }; DECK_SIZE];
    let mut i = 0u8;
    for role in Role::ALL {
        for _ in 0..COPIES_PER_ROLE {
            deck[i as usize] = Card {
                id: CardId::from_index(i),
                role,
                revealed: false,
            };
            i += 1;
        }
    }
    deck
}
