//! Public Coup types. All of these are `Copy` and heap-free.

/// Number of distinct character roles.
pub const ROLE_COUNT: usize = 5;
/// Copies of each role in the Court deck.
pub const COPIES_PER_ROLE: u8 = 3;
/// Total character cards.
pub const CARD_COUNT: u8 = 15;
/// Default coin bank.
pub const DEFAULT_BANK: u8 = 50;
/// Influence cards dealt to each player.
pub const STARTING_INFLUENCE: u8 = 2;
/// Coup cost.
pub const COUP_COST: u8 = 7;
/// Assassinate cost, paid when the action is declared.
pub const ASSASSINATE_COST: u8 = 3;
/// A player with this many coins must Coup.
pub const MUST_COUP_COINS: u8 = 10;
/// Maximum seats.
pub const MAX_PLAYERS: usize = 6;
/// Maximum legal moves in any phase. Action phase with 6 players is 19.
pub const MAX_MOVES: usize = 32;
/// Sentinel for "no player".
pub const NO_PLAYER: u8 = 7;

/// Character roles. Discriminants match the 3-bit packed encoding (1..=5).
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    Duke = 1,
    Assassin = 2,
    Captain = 3,
    Ambassador = 4,
    Contessa = 5,
}

impl Role {
    /// All roles in packed order.
    pub const ALL: [Role; 5] = [
        Role::Duke,
        Role::Assassin,
        Role::Captain,
        Role::Ambassador,
        Role::Contessa,
    ];

    /// Decode a packed role nibble. `0` is empty.
    #[inline]
    pub const fn from_packed(value: u8) -> Option<Role> {
        match value {
            1 => Some(Role::Duke),
            2 => Some(Role::Assassin),
            3 => Some(Role::Captain),
            4 => Some(Role::Ambassador),
            5 => Some(Role::Contessa),
            _ => None,
        }
    }

    /// Packed nibble, 1..=5.
    #[inline]
    pub const fn packed(self) -> u8 {
        self as u8
    }

    /// Index in `0..5`.
    #[inline]
    pub const fn index(self) -> usize {
        (self as u8 - 1) as usize
    }
}

/// Turn actions.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ActionKind {
    Income = 0,
    ForeignAid = 1,
    Coup = 2,
    Tax = 3,
    Assassinate = 4,
    Steal = 5,
    Exchange = 6,
}

impl ActionKind {
    /// Decode a packed action.
    #[inline]
    pub const fn from_packed(value: u8) -> Option<ActionKind> {
        match value {
            0 => Some(ActionKind::Income),
            1 => Some(ActionKind::ForeignAid),
            2 => Some(ActionKind::Coup),
            3 => Some(ActionKind::Tax),
            4 => Some(ActionKind::Assassinate),
            5 => Some(ActionKind::Steal),
            6 => Some(ActionKind::Exchange),
            _ => None,
        }
    }

    /// Role claimed by this action, if any.
    #[inline]
    pub const fn claimed_role(self) -> Option<Role> {
        match self {
            ActionKind::Tax => Some(Role::Duke),
            ActionKind::Assassinate => Some(Role::Assassin),
            ActionKind::Steal => Some(Role::Captain),
            ActionKind::Exchange => Some(Role::Ambassador),
            _ => None,
        }
    }

    /// Whether the action can be blocked.
    #[inline]
    pub const fn is_blockable(self) -> bool {
        matches!(
            self,
            ActionKind::ForeignAid | ActionKind::Steal | ActionKind::Assassinate
        )
    }

    /// Whether the action needs a target.
    #[inline]
    pub const fn needs_target(self) -> bool {
        matches!(
            self,
            ActionKind::Coup | ActionKind::Assassinate | ActionKind::Steal
        )
    }
}

/// Engine phases.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Phase {
    AwaitAction = 0,
    AwaitActionChallenge = 1,
    AwaitProve = 2,
    AwaitBlock = 3,
    AwaitBlockChallenge = 4,
    AwaitLoseInfluence = 5,
    AwaitExchange = 6,
    GameOver = 7,
}

impl Phase {
    /// Decode a packed phase.
    #[inline]
    pub const fn from_packed(value: u8) -> Option<Phase> {
        match value {
            0 => Some(Phase::AwaitAction),
            1 => Some(Phase::AwaitActionChallenge),
            2 => Some(Phase::AwaitProve),
            3 => Some(Phase::AwaitBlock),
            4 => Some(Phase::AwaitBlockChallenge),
            5 => Some(Phase::AwaitLoseInfluence),
            6 => Some(Phase::AwaitExchange),
            7 => Some(Phase::GameOver),
            _ => None,
        }
    }
}

/// Whether a challenge is against an action claim or a block claim.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ClaimSource {
    Action = 0,
    Block = 1,
}

/// Continuation after an influence loss.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Continuation {
    EndTurn = 0,
    OpenBlockOrResolve = 1,
    ResolveAction = 2,
    CancelAction = 3,
    BlockSucceeded = 4,
    AfterFailedBlockChallenge = 5,
}

impl Continuation {
    /// Decode a packed continuation.
    #[inline]
    pub const fn from_packed(value: u8) -> Option<Continuation> {
        match value {
            0 => Some(Continuation::EndTurn),
            1 => Some(Continuation::OpenBlockOrResolve),
            2 => Some(Continuation::ResolveAction),
            3 => Some(Continuation::CancelAction),
            4 => Some(Continuation::BlockSucceeded),
            5 => Some(Continuation::AfterFailedBlockChallenge),
            _ => None,
        }
    }
}

/// A legal command. Unused fields are zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Move {
    /// Seat that issues the command.
    pub player: u8,
    /// Command kind.
    pub kind: MoveKind,
    /// Target seat, block role, influence index, or first exchange index.
    pub a: u8,
    /// Second exchange index.
    pub b: u8,
}

/// Command kinds.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MoveKind {
    Income = 0,
    ForeignAid = 1,
    Coup = 2,
    Tax = 3,
    Assassinate = 4,
    Steal = 5,
    Exchange = 6,
    Challenge = 7,
    Pass = 8,
    Block = 9,
    Prove = 10,
    Concede = 11,
    Reveal = 12,
    ReturnCards = 13,
}

impl Move {
    /// Income.
    #[inline]
    pub const fn income(player: u8) -> Self {
        Self {
            player,
            kind: MoveKind::Income,
            a: 0,
            b: 0,
        }
    }

    /// Foreign Aid.
    #[inline]
    pub const fn foreign_aid(player: u8) -> Self {
        Self {
            player,
            kind: MoveKind::ForeignAid,
            a: 0,
            b: 0,
        }
    }

    /// Coup a living opponent.
    #[inline]
    pub const fn coup(player: u8, target: u8) -> Self {
        Self {
            player,
            kind: MoveKind::Coup,
            a: target,
            b: 0,
        }
    }

    /// Tax, claiming Duke.
    #[inline]
    pub const fn tax(player: u8) -> Self {
        Self {
            player,
            kind: MoveKind::Tax,
            a: 0,
            b: 0,
        }
    }

    /// Assassinate, claiming Assassin.
    #[inline]
    pub const fn assassinate(player: u8, target: u8) -> Self {
        Self {
            player,
            kind: MoveKind::Assassinate,
            a: target,
            b: 0,
        }
    }

    /// Steal, claiming Captain.
    #[inline]
    pub const fn steal(player: u8, target: u8) -> Self {
        Self {
            player,
            kind: MoveKind::Steal,
            a: target,
            b: 0,
        }
    }

    /// Exchange, claiming Ambassador.
    #[inline]
    pub const fn exchange(player: u8) -> Self {
        Self {
            player,
            kind: MoveKind::Exchange,
            a: 0,
            b: 0,
        }
    }

    /// Challenge the current claim.
    #[inline]
    pub const fn challenge(player: u8) -> Self {
        Self {
            player,
            kind: MoveKind::Challenge,
            a: 0,
            b: 0,
        }
    }

    /// Pass in a challenge or block window.
    #[inline]
    pub const fn pass(player: u8) -> Self {
        Self {
            player,
            kind: MoveKind::Pass,
            a: 0,
            b: 0,
        }
    }

    /// Block with a role claim.
    #[inline]
    pub const fn block(player: u8, role: Role) -> Self {
        Self {
            player,
            kind: MoveKind::Block,
            a: role.packed(),
            b: 0,
        }
    }

    /// Prove a challenged claim with a live influence index.
    #[inline]
    pub const fn prove(player: u8, influence_index: u8) -> Self {
        Self {
            player,
            kind: MoveKind::Prove,
            a: influence_index,
            b: 0,
        }
    }

    /// Concede a challenged claim.
    #[inline]
    pub const fn concede(player: u8) -> Self {
        Self {
            player,
            kind: MoveKind::Concede,
            a: 0,
            b: 0,
        }
    }

    /// Reveal a live influence.
    #[inline]
    pub const fn reveal(player: u8, influence_index: u8) -> Self {
        Self {
            player,
            kind: MoveKind::Reveal,
            a: influence_index,
            b: 0,
        }
    }

    /// Return two cards from the exchange pool by index.
    #[inline]
    pub const fn return_cards(player: u8, i: u8, j: u8) -> Self {
        Self {
            player,
            kind: MoveKind::ReturnCards,
            a: i,
            b: j,
        }
    }
}

/// Stack-allocated legal-move buffer.
#[derive(Clone, Copy, Debug)]
pub struct MoveList {
    items: [Move; MAX_MOVES],
    len: u8,
}

impl MoveList {
    /// Empty list.
    #[inline]
    pub const fn new() -> Self {
        Self {
            items: [Move {
                player: 0,
                kind: MoveKind::Pass,
                a: 0,
                b: 0,
            }; MAX_MOVES],
            len: 0,
        }
    }

    /// Number of moves.
    #[inline]
    pub const fn len(&self) -> usize {
        self.len as usize
    }

    /// Whether the list is empty.
    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Slice of legal moves.
    #[inline]
    pub fn as_slice(&self) -> &[Move] {
        &self.items[..self.len as usize]
    }

    /// Push a move. Panics if the buffer is full; the engine never exceeds `MAX_MOVES`.
    #[inline]
    pub fn push(&mut self, mv: Move) {
        let i = self.len as usize;
        debug_assert!(i < MAX_MOVES, "legal move buffer overflow");
        if i < MAX_MOVES {
            self.items[i] = mv;
            self.len += 1;
        }
    }

    /// Whether `mv` is in the list.
    #[inline]
    pub fn contains(&self, mv: Move) -> bool {
        self.as_slice().iter().any(|item| *item == mv)
    }
}

impl Default for MoveList {
    fn default() -> Self {
        Self::new()
    }
}

/// Why a command was rejected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApplyError {
    /// Game already finished.
    GameOver,
    /// Seat is not in this game.
    UnknownPlayer,
    /// Eliminated players cannot act.
    Eliminated,
    /// Command is illegal in the current phase.
    WrongPhase,
    /// Command issued by the wrong seat.
    NotActor,
    /// Player with 10+ coins must Coup.
    MustCoup,
    /// Not enough coins for Coup or Assassinate.
    InsufficientCoins,
    /// Target is missing or eliminated.
    InvalidTarget,
    /// Cannot Coup, Assassinate, or Steal yourself.
    CannotTargetSelf,
    /// Player already responded, or is not pending.
    AlreadyResponded,
    /// Claimant cannot challenge or pass their own claim window.
    CannotChallengeSelf,
    /// Role cannot block this action.
    InvalidBlockRole,
    /// Seat cannot block this action.
    NotEligibleToBlock,
    /// Influence does not match the claimed role.
    CannotProve,
    /// Influence or exchange index is out of range.
    InvalidIndex,
    /// Exchange return is illegal.
    InvalidReturnCards,
    /// Setup is illegal.
    InvalidSetup,
}

/// Why an invariant failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InvariantFailure {
    /// Packed bits could not be decoded.
    CorruptPacking,
    /// Card count is not 15.
    CardCount,
    /// Role multiset is not 3 of each.
    CardMultiset,
    /// A coin count is invalid.
    NegativeCoins,
    /// Player coins plus treasury do not equal the bank.
    CoinAccounting,
    /// Non-terminal state has no legal command.
    Deadlock,
    /// Winner / living-player invariant failed.
    Winner,
    /// Player count or seat fields are out of range.
    BadPlayers,
}

/// Result of a finished or capped rollout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameResult {
    /// Winning seat, if the game finished.
    pub winner: Option<u8>,
    /// Transitions applied.
    pub transitions: u32,
    /// Whether the game reached GameOver.
    pub finished: bool,
}
