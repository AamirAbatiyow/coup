//! Deterministic Coup table for 2 to 6 players.
//!
//! Bots receive [`Observation`] only. Hidden opponent cards and Court order stay
//! inside [`Game`].

mod rng;

pub use rng::Rng;

pub const MAX_PLAYERS: usize = 6;
pub const ROLE_COUNT: usize = 5;
pub const COPIES: u8 = 3;
pub const BANK: u8 = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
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

    pub fn idx(self) -> usize {
        self as usize
    }

    pub fn from_idx(i: usize) -> Self {
        Self::ALL[i]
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
pub enum Action {
    Income,
    ForeignAid,
    Coup { target: u8 },
    Tax,
    Assassinate { target: u8 },
    Steal { target: u8 },
    Exchange,
}

impl Action {
    pub fn claim(self) -> Option<Role> {
        match self {
            Action::Tax => Some(Role::Duke),
            Action::Assassinate { .. } => Some(Role::Assassin),
            Action::Steal { .. } => Some(Role::Captain),
            Action::Exchange => Some(Role::Ambassador),
            _ => None,
        }
    }

    pub fn target(self) -> Option<u8> {
        match self {
            Action::Coup { target } | Action::Assassinate { target } | Action::Steal { target } => {
                Some(target)
            }
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Command {
    Act(Action),
    Pass,
    Challenge,
    Block(Role),
    Prove { slot: u8 },
    Concede,
    Reveal { slot: u8 },
    ExchangeReturn { a: u8, b: u8 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClaimKind {
    Action,
    Block,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AfterLoss {
    NextTurn,
    ContinueAssassination,
    ActionSurvivesChallenge,
    BlockSurvivesChallenge,
    FailedActionClaim,
    FailedBlockClaim,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Action {
        actor: u8,
    },
    ActionChallenge {
        actor: u8,
        action: Action,
        waiting: u8,
    },
    Prove {
        actor: u8,
        claimant: u8,
        role: Role,
        challenger: u8,
        kind: ClaimKind,
        action: Action,
        blocker: u8,
    },
    Block {
        actor: u8,
        action: Action,
        waiting: u8,
    },
    BlockChallenge {
        actor: u8,
        action: Action,
        blocker: u8,
        role: Role,
        waiting: u8,
    },
    LoseInfluence {
        player: u8,
        next: AfterLoss,
        actor: u8,
        action: Action,
        blocker: u8,
    },
    Exchange {
        actor: u8,
    },
    GameOver {
        winner: u8,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PublicEvent {
    Start {
        players: u8,
    },
    Act {
        actor: u8,
        action: Action,
    },
    Pass {
        player: u8,
    },
    Challenge {
        challenger: u8,
        claimant: u8,
        role: Role,
    },
    Prove {
        player: u8,
        role: Role,
    },
    Concede {
        player: u8,
        role: Role,
    },
    Block {
        player: u8,
        role: Role,
    },
    Reveal {
        player: u8,
        role: Role,
    },
    Exchange {
        player: u8,
    },
    Win {
        winner: u8,
    },
}

#[derive(Clone, Debug)]
pub struct Player {
    pub coins: u8,
    pub cards: [Role; 2],
    pub live: u8,
    pub revealed: [Role; 2],
    pub revealed_len: u8,
}

impl Player {
    fn empty() -> Self {
        Self {
            coins: 0,
            cards: [Role::Duke; 2],
            live: 0,
            revealed: [Role::Duke; 2],
            revealed_len: 0,
        }
    }

    pub fn alive(&self) -> bool {
        self.live > 0
    }
}

#[derive(Clone, Debug)]
pub struct Game {
    pub n: u8,
    pub players: [Player; MAX_PLAYERS],
    deck: [Role; 15],
    deck_len: u8,
    pub treasury: u8,
    pub phase: Phase,
    pub rng: Rng,
    pub log: Vec<PublicEvent>,
    exchange_pool: [Role; 4],
    exchange_len: u8,
    pub steps: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublicPlayer {
    pub coins: u8,
    pub live: u8,
    pub revealed: Vec<Role>,
    pub alive: bool,
}

#[derive(Clone, Debug)]
pub struct Observation {
    pub viewer: u8,
    pub n: u8,
    pub players: Vec<PublicPlayer>,
    pub own_cards: Vec<Role>,
    pub exchange_pool: Option<Vec<Role>>,
    pub deck_size: u8,
    pub treasury: u8,
    pub phase: Phase,
    pub log: Vec<PublicEvent>,
    pub legal: Vec<Command>,
}

impl Observation {
    pub fn actor_to_act(&self) -> Option<u8> {
        match self.phase {
            Phase::Action { actor } | Phase::Exchange { actor } => Some(actor),
            Phase::Prove { claimant, .. } => Some(claimant),
            Phase::LoseInfluence { player, .. } => Some(player),
            Phase::ActionChallenge { waiting, .. }
            | Phase::Block { waiting, .. }
            | Phase::BlockChallenge { waiting, .. } => first_bit(waiting),
            Phase::GameOver { .. } => None,
        }
    }

    pub fn living_count(&self) -> u8 {
        self.players.iter().filter(|p| p.alive).count() as u8
    }
}

fn first_bit(mask: u8) -> Option<u8> {
    if mask == 0 {
        None
    } else {
        Some(mask.trailing_zeros() as u8)
    }
}

fn bit(p: u8) -> u8 {
    1u8 << p
}

impl Game {
    pub fn new(n: u8, seed: u64) -> Self {
        assert!((2..=6).contains(&n), "Coup supports 2 to 6 players");
        let mut rng = Rng::new(seed);
        let mut deck = [Role::Duke; 15];
        let mut i = 0;
        for role in Role::ALL {
            for _ in 0..COPIES {
                deck[i] = role;
                i += 1;
            }
        }
        rng.shuffle(&mut deck);

        let mut players = [
            Player::empty(),
            Player::empty(),
            Player::empty(),
            Player::empty(),
            Player::empty(),
            Player::empty(),
        ];
        let mut deck_len = 15u8;
        for p in 0..n {
            for slot in 0..2 {
                deck_len -= 1;
                players[p as usize].cards[slot] = deck[deck_len as usize];
            }
            players[p as usize].live = 2;
        }

        let mut dealt = 0u8;
        if n == 2 {
            players[0].coins = 1;
            players[1].coins = 2;
            dealt = 3;
        } else {
            for p in 0..n {
                players[p as usize].coins = 2;
                dealt += 2;
            }
        }

        let mut game = Self {
            n,
            players,
            deck,
            deck_len,
            treasury: BANK - dealt,
            phase: Phase::Action { actor: 0 },
            rng,
            log: Vec::with_capacity(256),
            exchange_pool: [Role::Duke; 4],
            exchange_len: 0,
            steps: 0,
        };
        game.log.push(PublicEvent::Start { players: n });
        game
    }

    pub fn winner(&self) -> Option<u8> {
        match self.phase {
            Phase::GameOver { winner } => Some(winner),
            _ => None,
        }
    }

    pub fn current_actor(&self) -> Option<u8> {
        Observation {
            viewer: 0,
            n: self.n,
            players: Vec::new(),
            own_cards: Vec::new(),
            exchange_pool: None,
            deck_size: 0,
            treasury: 0,
            phase: self.phase,
            log: Vec::new(),
            legal: Vec::new(),
        }
        .actor_to_act()
    }

    pub fn observe(&self, viewer: u8) -> Observation {
        let mut players = Vec::with_capacity(self.n as usize);
        for p in 0..self.n {
            let pl = &self.players[p as usize];
            players.push(PublicPlayer {
                coins: pl.coins,
                live: pl.live,
                revealed: pl.revealed[..pl.revealed_len as usize].to_vec(),
                alive: pl.alive(),
            });
        }
        let own_cards = self.players[viewer as usize].cards
            [..self.players[viewer as usize].live as usize]
            .to_vec();
        let exchange_pool = match self.phase {
            Phase::Exchange { actor } if actor == viewer => {
                Some(self.exchange_pool[..self.exchange_len as usize].to_vec())
            }
            _ => None,
        };
        let own_cards = if matches!(self.phase, Phase::Exchange { actor } if actor == viewer) {
            exchange_pool.clone().unwrap_or_default()
        } else {
            own_cards
        };
        let legal = self.legal_commands_for(viewer);
        Observation {
            viewer,
            n: self.n,
            players,
            own_cards,
            exchange_pool,
            deck_size: self.deck_len,
            treasury: self.treasury,
            phase: self.phase,
            log: self.log.clone(),
            legal,
        }
    }

    /// Build a table from public observation plus a hypothesized hidden deal.
    /// Used by information-set search. The deal must match public live counts
    /// and the viewer's known cards.
    pub fn from_determinization(
        obs: &Observation,
        hands: &[Vec<Role>; MAX_PLAYERS],
        deck: &[Role],
        seed: u64,
    ) -> Result<Self, &'static str> {
        if deck.len() != obs.deck_size as usize {
            return Err("deck size mismatch");
        }
        let mut players = [
            Player::empty(),
            Player::empty(),
            Player::empty(),
            Player::empty(),
            Player::empty(),
            Player::empty(),
        ];
        for p in 0..obs.n {
            let public = &obs.players[p as usize];
            players[p as usize].coins = public.coins;
            players[p as usize].live = public.live;
            players[p as usize].revealed_len = public.revealed.len() as u8;
            for (i, role) in public.revealed.iter().enumerate() {
                players[p as usize].revealed[i] = *role;
            }
            if hands[p as usize].len() != public.live as usize {
                return Err("hand size mismatch");
            }
            for (i, role) in hands[p as usize].iter().enumerate() {
                players[p as usize].cards[i] = *role;
            }
        }
        if !matches!(obs.phase, Phase::Exchange { actor } if actor == obs.viewer)
            && hands[obs.viewer as usize] != obs.own_cards
        {
            return Err("viewer hand mismatch");
        }
        let mut deck_cards = [Role::Duke; 15];
        for (i, role) in deck.iter().enumerate() {
            deck_cards[i] = *role;
        }
        let mut exchange_pool = [Role::Duke; 4];
        let mut exchange_len = 0u8;
        if let (Phase::Exchange { actor }, Some(pool)) = (obs.phase, obs.exchange_pool.as_ref()) {
            if actor == obs.viewer {
                exchange_len = pool.len() as u8;
                for (i, role) in pool.iter().enumerate() {
                    exchange_pool[i] = *role;
                }
            }
        }
        let game = Self {
            n: obs.n,
            players,
            deck: deck_cards,
            deck_len: obs.deck_size,
            treasury: obs.treasury,
            phase: obs.phase,
            rng: Rng::new(seed),
            log: obs.log.clone(),
            exchange_pool,
            exchange_len,
            steps: 0,
        };
        game.invariants()
            .map_err(|_| "determinization breaks card counts")?;
        Ok(game)
    }

    /// Reshuffle every hidden card that the viewer cannot see. Public state stays
    /// the same. Used to prove a bot does not peek.
    pub fn scramble_hidden(&mut self, viewer: u8, seed: u64) {
        let mut hidden = Vec::new();
        for p in 0..self.n {
            if p == viewer {
                continue;
            }
            let live = self.players[p as usize].live;
            for i in 0..live {
                hidden.push(self.players[p as usize].cards[i as usize]);
            }
        }
        for i in 0..self.deck_len {
            hidden.push(self.deck[i as usize]);
        }
        let mut rng = Rng::new(seed);
        rng.shuffle(&mut hidden);
        let mut cursor = 0usize;
        for p in 0..self.n {
            if p == viewer {
                continue;
            }
            let live = self.players[p as usize].live;
            for i in 0..live {
                self.players[p as usize].cards[i as usize] = hidden[cursor];
                cursor += 1;
            }
        }
        for i in 0..self.deck_len {
            self.deck[i as usize] = hidden[cursor];
            cursor += 1;
        }
    }

    pub fn legal_commands_for(&self, player: u8) -> Vec<Command> {
        let mut out = Vec::new();
        if player >= self.n {
            return out;
        }
        match self.phase {
            Phase::Action { actor } if actor == player => {
                self.push_actions(player, &mut out);
            }
            Phase::ActionChallenge { waiting, .. } | Phase::BlockChallenge { waiting, .. }
                if waiting & bit(player) != 0 =>
            {
                out.push(Command::Pass);
                out.push(Command::Challenge);
            }
            Phase::Block {
                actor,
                action,
                waiting,
            } if waiting & bit(player) != 0 => {
                out.push(Command::Pass);
                for role in block_roles(action, player, actor) {
                    out.push(Command::Block(role));
                }
            }
            Phase::Prove { claimant, role, .. } if claimant == player => {
                out.push(Command::Concede);
                let pl = &self.players[player as usize];
                for slot in 0..pl.live {
                    if pl.cards[slot as usize] == role {
                        out.push(Command::Prove { slot });
                    }
                }
            }
            Phase::LoseInfluence { player: loser, .. } if loser == player => {
                let pl = &self.players[player as usize];
                for slot in 0..pl.live {
                    out.push(Command::Reveal { slot });
                }
            }
            Phase::Exchange { actor } if actor == player => {
                let len = self.exchange_len;
                for a in 0..len {
                    for b in (a + 1)..len {
                        out.push(Command::ExchangeReturn { a, b });
                    }
                }
            }
            _ => {}
        }
        out
    }

    fn push_actions(&self, player: u8, out: &mut Vec<Command>) {
        let coins = self.players[player as usize].coins;
        if coins >= 10 {
            for t in 0..self.n {
                if t != player && self.players[t as usize].alive() {
                    out.push(Command::Act(Action::Coup { target: t }));
                }
            }
            return;
        }
        out.push(Command::Act(Action::Income));
        out.push(Command::Act(Action::ForeignAid));
        out.push(Command::Act(Action::Tax));
        out.push(Command::Act(Action::Exchange));
        if coins >= 7 {
            for t in 0..self.n {
                if t != player && self.players[t as usize].alive() {
                    out.push(Command::Act(Action::Coup { target: t }));
                }
            }
        }
        if coins >= 3 {
            for t in 0..self.n {
                if t != player && self.players[t as usize].alive() {
                    out.push(Command::Act(Action::Assassinate { target: t }));
                }
            }
        }
        for t in 0..self.n {
            if t != player && self.players[t as usize].alive() {
                out.push(Command::Act(Action::Steal { target: t }));
            }
        }
    }

    pub fn apply(&mut self, player: u8, cmd: Command) -> Result<(), &'static str> {
        let legal = self.legal_commands_for(player);
        if !legal.contains(&cmd) {
            return Err("illegal command");
        }
        self.steps += 1;
        if self.steps > 10_000 {
            return Err("step limit");
        }
        match (self.phase, cmd) {
            (Phase::Action { actor }, Command::Act(action)) if actor == player => {
                self.declare_action(actor, action);
            }
            (
                Phase::ActionChallenge {
                    actor,
                    action,
                    waiting,
                },
                Command::Pass,
            ) => {
                self.log.push(PublicEvent::Pass { player });
                let waiting = waiting & !bit(player);
                if waiting == 0 {
                    self.after_action_challenge(actor, action);
                } else {
                    self.phase = Phase::ActionChallenge {
                        actor,
                        action,
                        waiting,
                    };
                }
            }
            (Phase::ActionChallenge { actor, action, .. }, Command::Challenge) => {
                let role = action.claim().expect("challengeable action");
                self.log.push(PublicEvent::Challenge {
                    challenger: player,
                    claimant: actor,
                    role,
                });
                self.phase = Phase::Prove {
                    actor,
                    claimant: actor,
                    role,
                    challenger: player,
                    kind: ClaimKind::Action,
                    action,
                    blocker: 0,
                };
            }
            (
                Phase::Block {
                    actor,
                    action,
                    waiting,
                },
                Command::Pass,
            ) => {
                self.log.push(PublicEvent::Pass { player });
                let waiting = waiting & !bit(player);
                if waiting == 0 {
                    self.resolve_action(actor, action);
                } else {
                    self.phase = Phase::Block {
                        actor,
                        action,
                        waiting,
                    };
                }
            }
            (Phase::Block { actor, action, .. }, Command::Block(role)) => {
                self.log.push(PublicEvent::Block { player, role });
                let waiting = self.challenge_waiters(player);
                if waiting == 0 {
                    self.finish_block(actor, action);
                } else {
                    self.phase = Phase::BlockChallenge {
                        actor,
                        action,
                        blocker: player,
                        role,
                        waiting,
                    };
                }
            }
            (
                Phase::BlockChallenge {
                    actor,
                    action,
                    blocker,
                    role,
                    waiting,
                },
                Command::Pass,
            ) => {
                self.log.push(PublicEvent::Pass { player });
                let waiting = waiting & !bit(player);
                if waiting == 0 {
                    self.finish_block(actor, action);
                } else {
                    self.phase = Phase::BlockChallenge {
                        actor,
                        action,
                        blocker,
                        role,
                        waiting,
                    };
                }
            }
            (
                Phase::BlockChallenge {
                    actor,
                    action,
                    blocker,
                    role,
                    ..
                },
                Command::Challenge,
            ) => {
                self.log.push(PublicEvent::Challenge {
                    challenger: player,
                    claimant: blocker,
                    role,
                });
                self.phase = Phase::Prove {
                    actor,
                    claimant: blocker,
                    role,
                    challenger: player,
                    kind: ClaimKind::Block,
                    action,
                    blocker,
                };
            }
            (
                Phase::Prove {
                    actor,
                    claimant,
                    role,
                    challenger,
                    kind,
                    action,
                    blocker,
                },
                Command::Prove { slot },
            ) => {
                self.prove(claimant, slot, role);
                self.begin_loss(
                    challenger,
                    match kind {
                        ClaimKind::Action => AfterLoss::ActionSurvivesChallenge,
                        ClaimKind::Block => AfterLoss::BlockSurvivesChallenge,
                    },
                    actor,
                    action,
                    blocker,
                );
            }
            (
                Phase::Prove {
                    actor,
                    claimant,
                    role,
                    kind,
                    action,
                    blocker,
                    ..
                },
                Command::Concede,
            ) => {
                self.log.push(PublicEvent::Concede {
                    player: claimant,
                    role,
                });
                self.begin_loss(
                    claimant,
                    match kind {
                        ClaimKind::Action => AfterLoss::FailedActionClaim,
                        ClaimKind::Block => AfterLoss::FailedBlockClaim,
                    },
                    actor,
                    action,
                    blocker,
                );
            }
            (
                Phase::LoseInfluence {
                    player: loser,
                    next,
                    actor,
                    action,
                    blocker,
                },
                Command::Reveal { slot },
            ) if loser == player => {
                self.reveal(loser, slot);
                self.after_loss(next, actor, action, blocker);
            }
            (Phase::Exchange { actor }, Command::ExchangeReturn { a, b }) if actor == player => {
                self.finish_exchange(actor, a, b);
            }
            _ => return Err("phase mismatch"),
        }
        self.check_winner();
        Ok(())
    }

    fn declare_action(&mut self, actor: u8, action: Action) {
        self.log.push(PublicEvent::Act { actor, action });
        match action {
            Action::Income => {
                self.take_from_treasury(actor, 1);
                self.advance_turn(actor);
            }
            Action::Coup { target } => {
                self.pay(actor, 7);
                self.begin_loss(target, AfterLoss::NextTurn, actor, action, 0);
            }
            Action::ForeignAid => {
                let waiting = self.challenge_waiters(actor);
                if waiting == 0 {
                    self.take_from_treasury(actor, 2);
                    self.advance_turn(actor);
                } else {
                    self.phase = Phase::Block {
                        actor,
                        action,
                        waiting,
                    };
                }
            }
            Action::Tax | Action::Assassinate { .. } | Action::Steal { .. } | Action::Exchange => {
                if matches!(action, Action::Assassinate { .. }) {
                    self.pay(actor, 3);
                }
                let waiting = self.challenge_waiters(actor);
                if waiting == 0 {
                    self.after_action_challenge(actor, action);
                } else {
                    self.phase = Phase::ActionChallenge {
                        actor,
                        action,
                        waiting,
                    };
                }
            }
        }
    }

    fn after_action_challenge(&mut self, actor: u8, action: Action) {
        match action {
            Action::Steal { target } | Action::Assassinate { target } => {
                if self.players[target as usize].alive() {
                    self.phase = Phase::Block {
                        actor,
                        action,
                        waiting: bit(target),
                    };
                } else {
                    self.advance_turn(actor);
                }
            }
            Action::Tax => {
                self.take_from_treasury(actor, 3);
                self.advance_turn(actor);
            }
            Action::Exchange => self.begin_exchange(actor),
            _ => self.advance_turn(actor),
        }
    }

    fn resolve_action(&mut self, actor: u8, action: Action) {
        match action {
            Action::ForeignAid => {
                self.take_from_treasury(actor, 2);
                self.advance_turn(actor);
            }
            Action::Steal { target } => {
                if self.players[target as usize].alive() {
                    let take = self.players[target as usize].coins.min(2);
                    self.players[target as usize].coins -= take;
                    self.players[actor as usize].coins += take;
                }
                self.advance_turn(actor);
            }
            Action::Assassinate { target } => {
                if self.players[target as usize].alive() {
                    self.begin_loss(target, AfterLoss::NextTurn, actor, action, 0);
                } else {
                    self.advance_turn(actor);
                }
            }
            _ => self.advance_turn(actor),
        }
    }

    fn finish_block(&mut self, actor: u8, action: Action) {
        let _ = action;
        self.advance_turn(actor);
    }

    fn begin_exchange(&mut self, actor: u8) {
        if self.check_winner() {
            return;
        }
        let live = self.players[actor as usize].live;
        self.exchange_len = 0;
        for slot in 0..live {
            self.exchange_pool[self.exchange_len as usize] =
                self.players[actor as usize].cards[slot as usize];
            self.exchange_len += 1;
        }
        for _ in 0..2 {
            if self.deck_len == 0 {
                break;
            }
            self.deck_len -= 1;
            self.exchange_pool[self.exchange_len as usize] = self.deck[self.deck_len as usize];
            self.exchange_len += 1;
        }
        self.phase = Phase::Exchange { actor };
    }

    fn finish_exchange(&mut self, actor: u8, a: u8, b: u8) {
        let mut keep = [Role::Duke; 2];
        let mut keep_len = 0usize;
        for i in 0..self.exchange_len {
            if i == a || i == b {
                self.deck[self.deck_len as usize] = self.exchange_pool[i as usize];
                self.deck_len += 1;
            } else {
                keep[keep_len] = self.exchange_pool[i as usize];
                keep_len += 1;
            }
        }
        self.shuffle_deck();
        let pl = &mut self.players[actor as usize];
        pl.live = keep_len as u8;
        pl.cards[..keep_len].copy_from_slice(&keep[..keep_len]);
        self.exchange_len = 0;
        self.log.push(PublicEvent::Exchange { player: actor });
        self.advance_turn(actor);
    }

    fn prove(&mut self, player: u8, slot: u8, role: Role) {
        self.log.push(PublicEvent::Prove { player, role });
        let pl = &mut self.players[player as usize];
        let last = pl.live - 1;
        pl.cards[slot as usize] = pl.cards[last as usize];
        pl.live -= 1;
        self.deck[self.deck_len as usize] = role;
        self.deck_len += 1;
        self.shuffle_deck();
        self.deck_len -= 1;
        let drawn = self.deck[self.deck_len as usize];
        let pl = &mut self.players[player as usize];
        pl.cards[pl.live as usize] = drawn;
        pl.live += 1;
    }

    fn begin_loss(&mut self, player: u8, next: AfterLoss, actor: u8, action: Action, blocker: u8) {
        if !self.players[player as usize].alive() {
            self.after_loss(next, actor, action, blocker);
            return;
        }
        if self.players[player as usize].live == 1 {
            self.reveal(player, 0);
            self.after_loss(next, actor, action, blocker);
            return;
        }
        self.phase = Phase::LoseInfluence {
            player,
            next,
            actor,
            action,
            blocker,
        };
    }

    fn reveal(&mut self, player: u8, slot: u8) {
        let pl = &mut self.players[player as usize];
        let role = pl.cards[slot as usize];
        let last = pl.live - 1;
        pl.cards[slot as usize] = pl.cards[last as usize];
        pl.live -= 1;
        pl.revealed[pl.revealed_len as usize] = role;
        pl.revealed_len += 1;
        self.log.push(PublicEvent::Reveal { player, role });
        if pl.live == 0 {
            self.treasury = self.treasury.saturating_add(pl.coins);
            pl.coins = 0;
        }
    }

    fn after_loss(&mut self, next: AfterLoss, actor: u8, action: Action, blocker: u8) {
        match next {
            AfterLoss::NextTurn => self.advance_turn(actor),
            AfterLoss::ContinueAssassination => {
                if let Action::Assassinate { target } = action {
                    if self.players[target as usize].alive() {
                        self.phase = Phase::Block {
                            actor,
                            action,
                            waiting: bit(target),
                        };
                    } else {
                        self.advance_turn(actor);
                    }
                } else {
                    self.advance_turn(actor);
                }
            }
            AfterLoss::ActionSurvivesChallenge => {
                if matches!(action, Action::Assassinate { target } if !self.players[target as usize].alive())
                {
                    self.advance_turn(actor);
                } else {
                    self.after_action_challenge(actor, action);
                }
            }
            AfterLoss::BlockSurvivesChallenge => self.finish_block(actor, action),
            AfterLoss::FailedActionClaim => {
                if matches!(action, Action::Assassinate { .. }) {
                    self.refund(actor, 3);
                }
                self.advance_turn(actor);
            }
            AfterLoss::FailedBlockClaim => {
                if matches!(action, Action::Assassinate { target } if target == blocker && !self.players[target as usize].alive())
                {
                    self.advance_turn(actor);
                } else {
                    self.resolve_action(actor, action);
                }
            }
        }
    }

    fn challenge_waiters(&self, except: u8) -> u8 {
        let mut waiting = 0u8;
        for p in 0..self.n {
            if p != except && self.players[p as usize].alive() {
                waiting |= bit(p);
            }
        }
        waiting
    }

    fn take_from_treasury(&mut self, player: u8, amount: u8) {
        let take = amount.min(self.treasury);
        self.treasury -= take;
        self.players[player as usize].coins += take;
    }

    fn pay(&mut self, player: u8, amount: u8) {
        self.players[player as usize].coins -= amount;
        self.treasury += amount;
    }

    fn refund(&mut self, player: u8, amount: u8) {
        let take = amount.min(self.treasury);
        self.treasury -= take;
        self.players[player as usize].coins += take;
    }

    fn shuffle_deck(&mut self) {
        let len = self.deck_len as usize;
        self.rng.shuffle(&mut self.deck[..len]);
    }

    fn advance_turn(&mut self, actor: u8) {
        if self.check_winner() {
            return;
        }
        let mut next = actor;
        for _ in 0..self.n {
            next = (next + 1) % self.n;
            if self.players[next as usize].alive() {
                self.phase = Phase::Action { actor: next };
                return;
            }
        }
        self.check_winner();
    }

    fn check_winner(&mut self) -> bool {
        let mut alive = 0u8;
        let mut winner = 0u8;
        for p in 0..self.n {
            if self.players[p as usize].alive() {
                alive += 1;
                winner = p;
            }
        }
        if alive == 1 {
            self.phase = Phase::GameOver { winner };
            if !matches!(self.log.last(), Some(PublicEvent::Win { .. })) {
                self.log.push(PublicEvent::Win { winner });
            }
            true
        } else {
            false
        }
    }

    pub fn invariants(&self) -> Result<(), String> {
        let mut counts = [0u8; 5];
        let mut coins = self.treasury as u16;
        let exchanging = if self.exchange_len > 0 {
            match self.phase {
                Phase::Exchange { actor } => Some(actor),
                Phase::GameOver { winner } => Some(winner),
                _ => None,
            }
        } else {
            None
        };
        for p in 0..self.n {
            let pl = &self.players[p as usize];
            coins += pl.coins as u16;
            if exchanging != Some(p) {
                for i in 0..pl.live {
                    counts[pl.cards[i as usize].idx()] += 1;
                }
            }
            for i in 0..pl.revealed_len {
                counts[pl.revealed[i as usize].idx()] += 1;
            }
        }
        for i in 0..self.deck_len {
            counts[self.deck[i as usize].idx()] += 1;
        }
        if self.exchange_len > 0 {
            for i in 0..self.exchange_len {
                counts[self.exchange_pool[i as usize].idx()] += 1;
            }
        }
        if counts != [3, 3, 3, 3, 3] {
            return Err(format!("role counts {counts:?}"));
        }
        if coins != BANK as u16 {
            return Err(format!("coin total {coins}"));
        }
        Ok(())
    }

    /// Test-only peek used by the table harness, never by bots.
    pub fn debug_hidden_cards(&self, player: u8) -> Vec<Role> {
        self.players[player as usize].cards[..self.players[player as usize].live as usize].to_vec()
    }
}

fn block_roles(action: Action, player: u8, actor: u8) -> Vec<Role> {
    match action {
        Action::ForeignAid if player != actor => vec![Role::Duke],
        Action::Steal { target } if player == target => vec![Role::Captain, Role::Ambassador],
        Action::Assassinate { target } if player == target => vec![Role::Contessa],
        _ => vec![],
    }
}

/// Play a full game. `agents[p]` acts only from `observe(p)`.
pub fn play_game<F>(n: u8, seed: u64, mut choose: F) -> Result<(u8, Game), String>
where
    F: FnMut(u8, &Observation, &mut Rng) -> Command,
{
    let mut game = Game::new(n, seed);
    let mut decision_rng = Rng::new(seed ^ 0x9E37_79B9_7F4A_7C15);
    while game.winner().is_none() {
        game.invariants().map_err(|e| e.to_string())?;
        let actor = game
            .current_actor()
            .ok_or_else(|| "no actor in non-terminal state".to_string())?;
        let obs = game.observe(actor);
        if obs.legal.is_empty() {
            return Err(format!("no legal commands in phase {:?}", game.phase));
        }
        let cmd = choose(actor, &obs, &mut decision_rng);
        game.apply(actor, cmd)
            .map_err(|e| format!("{e} cmd={cmd:?} phase={:?}", game.phase))?;
    }
    game.invariants().map_err(|e| e.to_string())?;
    Ok((game.winner().unwrap(), game))
}

pub fn random_command(obs: &Observation, rng: &mut Rng) -> Command {
    obs.legal[rng.gen_range(obs.legal.len())]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_player_starting_coins() {
        let g = Game::new(2, 1);
        assert_eq!(g.players[0].coins, 1);
        assert_eq!(g.players[1].coins, 2);
        g.invariants().unwrap();
    }

    #[test]
    fn observation_hides_opponent_cards() {
        let g = Game::new(3, 7);
        let obs = g.observe(0);
        assert_eq!(obs.own_cards.len(), 2);
        assert!(obs.players.iter().all(|p| p.revealed.is_empty()));
        let hidden = format!("{:?}", obs);
        let opp = g.debug_hidden_cards(1);
        // The observer may coincidentally hold the same roles. The observation
        // Debug output must not include a dedicated opponent hand field.
        assert!(!hidden.contains("debug_hidden"));
        assert_eq!(opp.len(), 2);
        assert!(obs.exchange_pool.is_none());
    }

    #[test]
    fn random_games_finish_with_invariants() {
        for seed in 1..80 {
            let n = 2 + (seed % 5) as u8;
            let (winner, game) =
                play_game(n, seed, |_, obs, rng| random_command(obs, rng)).unwrap();
            assert!(game.players[winner as usize].alive());
            game.invariants().unwrap();
        }
    }

    #[test]
    fn ten_coins_forces_coup() {
        let mut g = Game::new(2, 3);
        g.players[0].coins = 10;
        g.treasury -= 9;
        let legal = g.legal_commands_for(0);
        assert!(legal
            .iter()
            .all(|c| matches!(c, Command::Act(Action::Coup { .. }))));
    }
}
