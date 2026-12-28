use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::SeedableRng;
use serde::{Deserialize, Serialize};

pub const COURT_SIZE: usize = 15;
pub const BANK: u8 = 50;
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

    pub fn label(self) -> &'static str {
        match self {
            Role::Duke => "Duke",
            Role::Assassin => "Assassin",
            Role::Captain => "Captain",
            Role::Ambassador => "Ambassador",
            Role::Contessa => "Contessa",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Command {
    Income,
    ForeignAid,
    Coup {
        target: usize,
    },
    Tax,
    Assassinate {
        target: usize,
    },
    Steal {
        target: usize,
    },
    Exchange,
    Challenge,
    Pass,
    Block {
        role: Role,
    },
    #[serde(rename_all = "camelCase")]
    Prove {
        hidden_index: usize,
    },
    Concede,
    #[serde(rename_all = "camelCase")]
    Reveal {
        hidden_index: usize,
    },
    Keep {
        indices: Vec<usize>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reject {
    WrongPhase,
    NotYourTurn,
    NotAllowed,
    BadTarget,
    InsufficientCoins,
    MustCoup,
    BadCard,
    BadExchange,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Player {
    pub name: String,
    pub coins: u8,
    pub hidden: Vec<Role>,
    pub revealed: Vec<Role>,
}

impl Player {
    pub fn alive(&self) -> bool {
        !self.hidden.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Income,
    ForeignAid,
    Coup { target: usize },
    Tax,
    Assassinate { target: usize },
    Steal { target: usize },
    Exchange,
}

impl Action {
    pub fn actor_claim(&self) -> Option<Role> {
        match self {
            Action::Tax => Some(Role::Duke),
            Action::Assassinate { .. } => Some(Role::Assassin),
            Action::Steal { .. } => Some(Role::Captain),
            Action::Exchange => Some(Role::Ambassador),
            Action::Income | Action::ForeignAid | Action::Coup { .. } => None,
        }
    }

    pub fn target(&self) -> Option<usize> {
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

    pub fn label(&self) -> &'static str {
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockClaim {
    pub player: usize,
    pub role: Role,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClaimSource {
    Action,
    Block,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AfterLoss {
    NextTurn { actor: usize },
    OpenBlock { action: Action, actor: usize },
    Resolve { action: Action, actor: usize },
    CancelAction { actor: usize },
    FinishAssassination { actor: usize, target: usize },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    AwaitingAction {
        actor: usize,
    },
    AwaitingActionChallenge {
        actor: usize,
        action: Action,
        pending: Vec<usize>,
    },
    AwaitingProve {
        claimant: usize,
        role: Role,
        challenger: usize,
        source: ClaimSource,
        actor: usize,
        action: Action,
        block: Option<BlockClaim>,
    },
    AwaitingBlock {
        actor: usize,
        action: Action,
        pending: Vec<usize>,
    },
    AwaitingBlockChallenge {
        actor: usize,
        action: Action,
        block: BlockClaim,
        pending: Vec<usize>,
    },
    AwaitingInfluenceLoss {
        player: usize,
        then: AfterLoss,
    },
    AwaitingExchange {
        player: usize,
        drawn: Vec<Role>,
    },
    GameOver {
        winner: usize,
    },
}

#[derive(Clone, Debug)]
pub struct Game {
    pub players: Vec<Player>,
    pub deck: Vec<Role>,
    pub treasury: u8,
    pub phase: Phase,
    pub log: Vec<String>,
    pub rng: StdRng,
    pub seed: u64,
}

impl Game {
    pub fn new(names: Vec<String>, seed: u64) -> Self {
        assert!(
            (MIN_PLAYERS..=MAX_PLAYERS).contains(&names.len()),
            "Coup needs 2 to 6 players"
        );
        let mut rng = StdRng::seed_from_u64(seed);
        let mut deck = full_court();
        deck.shuffle(&mut rng);
        let mut players = Vec::with_capacity(names.len());
        for name in names {
            let hidden = vec![deck.pop().unwrap(), deck.pop().unwrap()];
            players.push(Player {
                name,
                coins: 0,
                hidden,
                revealed: Vec::new(),
            });
        }
        let mut treasury = BANK;
        let two = players.len() == 2;
        for (i, player) in players.iter_mut().enumerate() {
            let start = if two && i == 0 { 1 } else { 2 };
            player.coins = start;
            treasury -= start;
        }
        let starter = players[0].name.clone();
        let game = Self {
            players,
            deck,
            treasury,
            phase: Phase::AwaitingAction { actor: 0 },
            log: vec![format!("{starter} opens the court.")],
            rng,
            seed,
        };
        game.assert_invariants();
        game
    }

    pub fn rigged(
        names: Vec<String>,
        hidden: Vec<Vec<Role>>,
        deck: Vec<Role>,
        coins: Vec<u8>,
        actor: usize,
    ) -> Self {
        let players = names
            .into_iter()
            .zip(hidden)
            .zip(coins)
            .map(|((name, hidden), coins)| Player {
                name,
                coins,
                hidden,
                revealed: Vec::new(),
            })
            .collect::<Vec<_>>();
        let spent: u8 = players.iter().map(|p| p.coins).sum();
        let game = Self {
            players,
            deck,
            treasury: BANK - spent,
            phase: Phase::AwaitingAction { actor },
            log: Vec::new(),
            rng: StdRng::seed_from_u64(1),
            seed: 1,
        };
        game.assert_invariants();
        game
    }

    pub fn living(&self) -> Vec<usize> {
        self.players
            .iter()
            .enumerate()
            .filter(|(_, p)| p.alive())
            .map(|(i, _)| i)
            .collect()
    }

    pub fn next_living(&self, from: usize) -> usize {
        let n = self.players.len();
        for step in 1..=n {
            let i = (from + step) % n;
            if self.players[i].alive() {
                return i;
            }
        }
        from
    }

    pub fn winner(&self) -> Option<usize> {
        let living = self.living();
        if living.len() == 1 {
            Some(living[0])
        } else {
            None
        }
    }

    pub fn push_log(&mut self, line: impl Into<String>) {
        self.log.push(line.into());
        if self.log.len() > 80 {
            self.log.remove(0);
        }
    }

    pub fn shuffle_deck(&mut self) {
        self.deck.shuffle(&mut self.rng);
    }

    pub fn assert_invariants(&self) {
        let mut roles = Vec::new();
        for player in &self.players {
            roles.extend(player.hidden.iter().copied());
            roles.extend(player.revealed.iter().copied());
            if !player.alive() {
                assert_eq!(player.coins, 0, "eliminated players return coins");
            }
        }
        roles.extend(self.deck.iter().copied());
        if let Phase::AwaitingExchange { drawn, .. } = &self.phase {
            roles.extend(drawn.iter().copied());
        }
        assert_eq!(roles.len(), COURT_SIZE, "card count");
        for role in Role::ALL {
            assert_eq!(
                roles.iter().filter(|r| **r == role).count(),
                3,
                "three {:?}",
                role
            );
        }
        let coins: u16 =
            self.treasury as u16 + self.players.iter().map(|p| p.coins as u16).sum::<u16>();
        assert_eq!(coins, BANK as u16, "coin conservation");
        match &self.phase {
            Phase::GameOver { winner } => {
                assert_eq!(self.winner(), Some(*winner));
            }
            _ => {
                assert!(self.living().len() >= 2);
            }
        }
    }
}

pub fn full_court() -> Vec<Role> {
    let mut deck = Vec::with_capacity(COURT_SIZE);
    for role in Role::ALL {
        deck.extend([role, role, role]);
    }
    deck
}
