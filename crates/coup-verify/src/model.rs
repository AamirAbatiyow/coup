//! Domain model: roles, compact game state, and setup constructors.

pub const ROLE_COUNT: usize = 5;
pub const MAX_PLAYERS: usize = 6;
pub const COUP_COST: u8 = 7;
pub const ASSASSINATE_COST: u8 = 3;
pub const MUST_COUP_COINS: u8 = 10;
pub const NO_PLAYER: u8 = 255;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Role {
    Duke = 0,
    Assassin = 1,
    Captain = 2,
    Ambassador = 3,
    Contessa = 4,
}

impl Role {
    pub const ALL: [Role; ROLE_COUNT] = [
        Role::Duke,
        Role::Assassin,
        Role::Captain,
        Role::Ambassador,
        Role::Contessa,
    ];

    pub fn idx(self) -> usize {
        self as usize
    }

    pub fn from_idx(idx: usize) -> Self {
        Role::ALL[idx]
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

impl ActionKind {
    pub fn claimed_role(self) -> Option<Role> {
        match self {
            ActionKind::Tax => Some(Role::Duke),
            ActionKind::Assassinate => Some(Role::Assassin),
            ActionKind::Steal => Some(Role::Captain),
            ActionKind::Exchange => Some(Role::Ambassador),
            ActionKind::Income | ActionKind::ForeignAid | ActionKind::Coup => None,
        }
    }

    pub fn blockable(self) -> bool {
        matches!(
            self,
            ActionKind::ForeignAid | ActionKind::Assassinate | ActionKind::Steal
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Declared {
    pub kind: ActionKind,
    pub target: u8,
}

impl Declared {
    pub fn new(kind: ActionKind, target: u8) -> Self {
        Self { kind, target }
    }

    pub fn untargeted(kind: ActionKind) -> Self {
        Self {
            kind,
            target: NO_PLAYER,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Source {
    Action,
    Block,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cont {
    EndTurn,
    OpenBlockOrResolve(Declared),
    Resolve(Declared),
    Cancel(Declared),
    BlockSucceeded,
    AfterFailedBlock(Declared),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Phase {
    AwaitAction,
    AwaitActionChallenge {
        action: Declared,
        claimed: Role,
        pending: u8,
    },
    AwaitProve {
        claimant: u8,
        challenger: u8,
        claimed: Role,
        source: Source,
        action: Declared,
    },
    AwaitProveRedraw {
        claimant: u8,
        challenger: u8,
        source: Source,
        action: Declared,
    },
    AwaitBlock {
        action: Declared,
        pending: u8,
    },
    AwaitBlockChallenge {
        action: Declared,
        blocker: u8,
        claimed: Role,
        pending: u8,
    },
    AwaitLoseInfluence {
        player: u8,
        then: Cont,
    },
    AwaitExchangeDraw {
        keep: u8,
        left: u8,
        drawn: [u8; ROLE_COUNT],
        held: [u8; ROLE_COUNT],
    },
    AwaitExchangeReturn {
        keep: u8,
        held: [u8; ROLE_COUNT],
    },
    GameOver {
        winner: u8,
    },
}

impl Phase {
    pub fn is_terminal(self) -> bool {
        matches!(self, Phase::GameOver { .. })
    }

    pub fn in_challenge_block_chain(self) -> bool {
        matches!(
            self,
            Phase::AwaitActionChallenge { .. }
                | Phase::AwaitProve { .. }
                | Phase::AwaitProveRedraw { .. }
                | Phase::AwaitBlock { .. }
                | Phase::AwaitBlockChallenge { .. }
                | Phase::AwaitLoseInfluence { .. }
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    Income,
    ForeignAid,
    Coup { target: u8 },
    Tax,
    Assassinate { target: u8 },
    Steal { target: u8 },
    Exchange,
    Challenge,
    Pass,
    Block { role: Role },
    Prove { role: Role },
    Concede,
    Reveal { role: Role },
    Return { a: Role, b: Role },
    Draw { role: Role },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Player {
    pub coins: u8,
    pub live: [u8; ROLE_COUNT],
    pub revealed: [u8; ROLE_COUNT],
}

impl Player {
    pub fn empty() -> Self {
        Self {
            coins: 0,
            live: [0; ROLE_COUNT],
            revealed: [0; ROLE_COUNT],
        }
    }

    pub fn live_n(self) -> u8 {
        self.live.iter().sum()
    }

    pub fn revealed_n(self) -> u8 {
        self.revealed.iter().sum()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Game {
    pub n: u8,
    pub copies: [u8; ROLE_COUNT],
    pub bank: u8,
    pub treasury: u8,
    pub actor: u8,
    pub players: [Player; MAX_PLAYERS],
    pub deck: [u8; ROLE_COUNT],
    pub phase: Phase,
}

#[derive(Clone, Debug)]
pub struct Setup {
    pub copies: [u8; ROLE_COUNT],
    pub bank: u8,
    pub treasury: u8,
    pub actor: u8,
    pub players: Vec<(u8, [u8; ROLE_COUNT], [u8; ROLE_COUNT])>,
    pub deck: [u8; ROLE_COUNT],
}

impl Game {
    pub fn deck_n(&self) -> u8 {
        self.deck.iter().sum()
    }

    pub fn player(&self, id: u8) -> &Player {
        &self.players[id as usize]
    }

    pub fn player_mut(&mut self, id: u8) -> &mut Player {
        &mut self.players[id as usize]
    }

    pub fn influence_count(&self, id: u8) -> u8 {
        match self.phase {
            Phase::AwaitProveRedraw { claimant, .. } if claimant == id => {
                self.player(id).live_n() + 1
            }
            Phase::AwaitExchangeDraw { keep, .. } | Phase::AwaitExchangeReturn { keep, .. }
                if self.actor == id =>
            {
                keep
            }
            _ => self.player(id).live_n(),
        }
    }

    pub fn is_alive(&self, id: u8) -> bool {
        self.influence_count(id) > 0
    }

    pub fn living_ids(&self) -> impl Iterator<Item = u8> + '_ {
        (0..self.n).filter(move |&id| self.is_alive(id))
    }

    pub fn living_count(&self) -> u8 {
        self.living_ids().count() as u8
    }

    pub fn next_living(&self, from: u8) -> Option<u8> {
        for step in 1..=self.n {
            let id = (from + step) % self.n;
            if self.is_alive(id) {
                return Some(id);
            }
        }
        None
    }

    pub fn pending_mask_except(&self, except: u8) -> u8 {
        let mut mask = 0u8;
        for id in 0..self.n {
            if id != except && self.is_alive(id) {
                mask |= 1 << id;
            }
        }
        mask
    }

    pub fn card_counts(&self) -> [u8; ROLE_COUNT] {
        let mut counts = self.deck;
        for id in 0..self.n {
            let p = self.player(id);
            for (count, (live, revealed)) in
                counts.iter_mut().zip(p.live.iter().zip(p.revealed.iter()))
            {
                *count += *live + *revealed;
            }
        }
        match self.phase {
            Phase::AwaitExchangeDraw { held, .. } | Phase::AwaitExchangeReturn { held, .. } => {
                for (count, held_n) in counts.iter_mut().zip(held.iter()) {
                    *count += *held_n;
                }
            }
            Phase::AwaitProveRedraw { .. } => {
                // Returned card is already in the deck; the drawn replacement is not yet held.
            }
            _ => {}
        }
        counts
    }

    pub fn coin_sum(&self) -> u16 {
        let mut sum = self.treasury as u16;
        for id in 0..self.n {
            sum += self.player(id).coins as u16;
        }
        sum
    }

    pub fn from_setup(setup: &Setup) -> Self {
        let n = setup.players.len() as u8;
        let mut players = [Player::empty(); MAX_PLAYERS];
        for (i, (coins, live, revealed)) in setup.players.iter().enumerate() {
            players[i] = Player {
                coins: *coins,
                live: *live,
                revealed: *revealed,
            };
        }
        Self {
            n,
            copies: setup.copies,
            bank: setup.bank,
            treasury: setup.treasury,
            actor: setup.actor,
            players,
            deck: setup.deck,
            phase: Phase::AwaitAction,
        }
    }
}

pub fn counts_from_roles(roles: &[Role]) -> [u8; ROLE_COUNT] {
    let mut counts = [0u8; ROLE_COUNT];
    for role in roles {
        counts[role.idx()] += 1;
    }
    counts
}

pub fn two_player_starting_coins(starter: u8, player: u8) -> u8 {
    if player == starter {
        1
    } else {
        2
    }
}

pub fn standard_starting_coins(n: u8, starter: u8, player: u8) -> u8 {
    if n == 2 {
        two_player_starting_coins(starter, player)
    } else {
        2
    }
}
