use crate::rng::Rng;
use crate::types::{
    Action, AfterLoss, Card, ClaimSource, Command, Event, GameError, Phase, Player, PlayerId, Role,
};

const BANK: u16 = 50;

#[derive(Clone, Debug)]
pub struct Game {
    pub players: Vec<Player>,
    pub deck: Vec<Role>,
    pub treasury: u16,
    pub phase: Phase,
    rng: Rng,
}

impl Game {
    pub fn new(player_count: usize, seed: u64) -> Result<Self, GameError> {
        if !(2..=6).contains(&player_count) {
            return Err(GameError::IllegalAction);
        }
        let mut rng = Rng::new(seed);
        let mut deck = Vec::with_capacity(15);
        for role in Role::ALL {
            for _ in 0..3 {
                deck.push(role);
            }
        }
        rng.shuffle(&mut deck);

        let mut players = Vec::with_capacity(player_count);
        let mut treasury = BANK;
        for i in 0..player_count {
            let coins = if player_count == 2 {
                if i == 0 {
                    1
                } else {
                    2
                }
            } else {
                2
            };
            treasury -= coins as u16;
            let cards = vec![
                Card::hidden(deck.pop().expect("deck")),
                Card::hidden(deck.pop().expect("deck")),
            ];
            players.push(Player {
                id: PlayerId(i as u8),
                coins,
                cards,
            });
        }

        Ok(Self {
            players,
            deck,
            treasury,
            phase: Phase::AwaitAction { actor: PlayerId(0) },
            rng,
        })
    }

    pub fn apply(&mut self, actor: PlayerId, command: Command) -> Result<Vec<Event>, GameError> {
        if matches!(self.phase, Phase::GameOver { .. }) {
            return Err(GameError::GameOver);
        }
        if actor.index() >= self.players.len() {
            return Err(GameError::NotEligible);
        }
        let mut events = match command {
            Command::Act { action } => self.on_act(actor, action)?,
            Command::Pass => self.on_pass(actor)?,
            Command::Challenge => self.on_challenge(actor)?,
            Command::Block { claim } => self.on_block(actor, claim)?,
            Command::Prove { card_index } => self.on_prove(actor, card_index)?,
            Command::Concede => self.on_concede(actor)?,
            Command::LoseInfluence { card_index } => self.on_lose(actor, card_index)?,
            Command::ExchangeKeep { keep } => self.on_exchange_keep(actor, keep)?,
        };
        self.check_winner(&mut events);
        Ok(events)
    }

    pub fn living(&self) -> Vec<PlayerId> {
        self.players
            .iter()
            .filter(|p| p.alive())
            .map(|p| p.id)
            .collect()
    }

    pub fn auto_command(&self, player: PlayerId) -> Option<Command> {
        match &self.phase {
            Phase::AwaitAction { actor } if *actor == player => {
                let coins = self.players[player.index()].coins;
                if coins >= 10 || coins >= 7 {
                    let target = self.living().into_iter().find(|id| *id != player)?;
                    Some(Command::Act {
                        action: Action::Coup { target },
                    })
                } else {
                    Some(Command::Act {
                        action: Action::Income,
                    })
                }
            }
            Phase::AwaitActionChallenge { pending, .. }
            | Phase::AwaitBlock { pending, .. }
            | Phase::AwaitBlockChallenge { pending, .. }
                if pending.contains(&player) =>
            {
                Some(Command::Pass)
            }
            Phase::AwaitProve {
                claimant, claim, ..
            } if *claimant == player => {
                let idx = self.players[player.index()]
                    .cards
                    .iter()
                    .position(|c| !c.revealed && c.role == *claim);
                Some(match idx {
                    Some(card_index) => Command::Prove { card_index },
                    None => Command::Concede,
                })
            }
            Phase::AwaitLoseInfluence { player: p, .. } if *p == player => {
                let card_index = self.players[player.index()]
                    .cards
                    .iter()
                    .position(|c| !c.revealed)?;
                Some(Command::LoseInfluence { card_index })
            }
            Phase::AwaitExchange { actor, pool, keep } if *actor == player => {
                Some(Command::ExchangeKeep {
                    keep: (0..*keep.min(&pool.len())).collect(),
                })
            }
            _ => None,
        }
    }

    fn on_act(&mut self, actor: PlayerId, action: Action) -> Result<Vec<Event>, GameError> {
        let Phase::AwaitAction { actor: current } = self.phase else {
            return Err(GameError::WrongPhase);
        };
        if actor != current {
            return Err(GameError::NotYourTurn);
        }
        if !self.players[actor.index()].alive() {
            return Err(GameError::NotEligible);
        }
        self.validate_action(actor, &action)?;
        let cost = action.cost();
        if cost > 0 {
            self.players[actor.index()].coins -= cost;
            self.treasury += cost as u16;
        }
        let mut events = vec![Event::Acted {
            actor,
            action: action.clone(),
        }];
        if let Some(claim) = action.claim() {
            let pending = self.others_living(actor);
            if pending.is_empty() {
                self.after_action_claim_stands(actor, action, &mut events);
            } else {
                self.phase = Phase::AwaitActionChallenge {
                    actor,
                    action,
                    claim,
                    pending,
                };
            }
        } else if action.blockable() {
            self.open_block_or_resolve(actor, action, &mut events);
        } else {
            self.resolve_action(actor, action, &mut events);
        }
        Ok(events)
    }

    fn validate_action(&self, actor: PlayerId, action: &Action) -> Result<(), GameError> {
        let coins = self.players[actor.index()].coins;
        if coins >= 10 && !matches!(action, Action::Coup { .. }) {
            return Err(GameError::MustCoup);
        }
        if coins < action.cost() {
            return Err(GameError::InsufficientCoins);
        }
        if let Some(target) = action.target() {
            if target == actor
                || target.index() >= self.players.len()
                || !self.players[target.index()].alive()
            {
                return Err(GameError::BadTarget);
            }
        }
        Ok(())
    }

    fn on_pass(&mut self, actor: PlayerId) -> Result<Vec<Event>, GameError> {
        match &self.phase {
            Phase::AwaitActionChallenge { pending, .. }
            | Phase::AwaitBlock { pending, .. }
            | Phase::AwaitBlockChallenge { pending, .. } => {
                if !pending.contains(&actor) {
                    return Err(if self.was_eligible(actor) {
                        GameError::AlreadyResponded
                    } else {
                        GameError::NotEligible
                    });
                }
            }
            _ => return Err(GameError::WrongPhase),
        }
        let mut events = vec![Event::Passed { player: actor }];
        match self.phase.clone() {
            Phase::AwaitActionChallenge {
                actor: action_actor,
                action,
                claim,
                mut pending,
            } => {
                pending.retain(|p| *p != actor);
                if pending.is_empty() {
                    self.after_action_claim_stands(action_actor, action, &mut events);
                } else {
                    self.phase = Phase::AwaitActionChallenge {
                        actor: action_actor,
                        action,
                        claim,
                        pending,
                    };
                }
            }
            Phase::AwaitBlock {
                actor: action_actor,
                action,
                mut pending,
            } => {
                pending.retain(|p| *p != actor);
                if pending.is_empty() {
                    self.resolve_action(action_actor, action, &mut events);
                } else {
                    self.phase = Phase::AwaitBlock {
                        actor: action_actor,
                        action,
                        pending,
                    };
                }
            }
            Phase::AwaitBlockChallenge {
                actor: action_actor,
                action,
                blocker,
                claim,
                mut pending,
            } => {
                pending.retain(|p| *p != actor);
                if pending.is_empty() {
                    self.advance_turn(action_actor, &mut events);
                } else {
                    self.phase = Phase::AwaitBlockChallenge {
                        actor: action_actor,
                        action,
                        blocker,
                        claim,
                        pending,
                    };
                }
            }
            _ => return Err(GameError::WrongPhase),
        }
        Ok(events)
    }

    fn was_eligible(&self, actor: PlayerId) -> bool {
        if actor.index() >= self.players.len() || !self.players[actor.index()].alive() {
            return false;
        }
        match &self.phase {
            Phase::AwaitActionChallenge { actor: a, .. } | Phase::AwaitBlock { actor: a, .. } => {
                *a != actor
            }
            Phase::AwaitBlockChallenge { blocker, .. } => *blocker != actor,
            _ => false,
        }
    }

    fn on_challenge(&mut self, actor: PlayerId) -> Result<Vec<Event>, GameError> {
        match self.phase.clone() {
            Phase::AwaitActionChallenge {
                actor: action_actor,
                action,
                claim,
                pending,
            } => {
                if !pending.contains(&actor) {
                    return Err(if self.was_eligible(actor) {
                        GameError::AlreadyResponded
                    } else {
                        GameError::NotEligible
                    });
                }
                self.phase = Phase::AwaitProve {
                    claimant: action_actor,
                    claim,
                    challenger: actor,
                    source: ClaimSource::Action,
                    actor: action_actor,
                    action,
                    blocker: None,
                };
                Ok(vec![Event::Challenged {
                    challenger: actor,
                    claimant: action_actor,
                }])
            }
            Phase::AwaitBlockChallenge {
                actor: action_actor,
                action,
                blocker,
                claim,
                pending,
            } => {
                if !pending.contains(&actor) {
                    return Err(if self.was_eligible(actor) {
                        GameError::AlreadyResponded
                    } else {
                        GameError::NotEligible
                    });
                }
                self.phase = Phase::AwaitProve {
                    claimant: blocker,
                    claim,
                    challenger: actor,
                    source: ClaimSource::Block,
                    actor: action_actor,
                    action,
                    blocker: Some(blocker),
                };
                Ok(vec![Event::Challenged {
                    challenger: actor,
                    claimant: blocker,
                }])
            }
            _ => Err(GameError::WrongPhase),
        }
    }

    fn on_block(&mut self, actor: PlayerId, claim: Role) -> Result<Vec<Event>, GameError> {
        let Phase::AwaitBlock {
            actor: action_actor,
            action,
            pending,
        } = self.phase.clone()
        else {
            return Err(GameError::WrongPhase);
        };
        if !pending.contains(&actor) {
            return Err(GameError::NotEligible);
        }
        if !block_claim_legal(&action, claim) {
            return Err(GameError::IllegalAction);
        }
        let mut events = vec![Event::Blocked {
            blocker: actor,
            claim,
        }];
        let challengers = self.others_living(actor);
        if challengers.is_empty() {
            self.advance_turn(action_actor, &mut events);
        } else {
            self.phase = Phase::AwaitBlockChallenge {
                actor: action_actor,
                action,
                blocker: actor,
                claim,
                pending: challengers,
            };
        }
        Ok(events)
    }

    fn on_prove(&mut self, actor: PlayerId, card_index: usize) -> Result<Vec<Event>, GameError> {
        let Phase::AwaitProve {
            claimant,
            claim,
            challenger,
            source,
            actor: action_actor,
            action,
            ..
        } = self.phase.clone()
        else {
            return Err(GameError::WrongPhase);
        };
        if actor != claimant {
            return Err(GameError::NotEligible);
        }
        let card = self.players[actor.index()]
            .cards
            .get(card_index)
            .ok_or(GameError::BadCard)?;
        if card.revealed || card.role != claim {
            return Err(GameError::BadCard);
        }
        let role = card.role;
        self.players[actor.index()].cards.remove(card_index);
        self.deck.push(role);
        self.rng.shuffle(&mut self.deck);
        let drawn = self.deck.pop().ok_or(GameError::IllegalAction)?;
        self.players[actor.index()].cards.push(Card::hidden(drawn));
        let mut events = vec![Event::Proved {
            claimant: actor,
            role,
        }];
        let then = match source {
            ClaimSource::Action => AfterLoss::ContinueAction {
                actor: action_actor,
                action,
            },
            ClaimSource::Block => AfterLoss::BlockHolds {
                actor: action_actor,
            },
        };
        self.begin_loss(challenger, then, &mut events);
        Ok(events)
    }

    fn on_concede(&mut self, actor: PlayerId) -> Result<Vec<Event>, GameError> {
        let Phase::AwaitProve {
            claimant,
            source,
            actor: action_actor,
            action,
            ..
        } = self.phase.clone()
        else {
            return Err(GameError::WrongPhase);
        };
        if actor != claimant {
            return Err(GameError::NotEligible);
        }
        let mut events = vec![Event::Conceded { claimant: actor }];
        let then = match source {
            ClaimSource::Action => AfterLoss::CancelAction {
                actor: action_actor,
                refund: action.cost(),
            },
            ClaimSource::Block => AfterLoss::ResolveAction {
                actor: action_actor,
                action,
            },
        };
        self.begin_loss(claimant, then, &mut events);
        Ok(events)
    }

    fn on_lose(&mut self, actor: PlayerId, card_index: usize) -> Result<Vec<Event>, GameError> {
        let Phase::AwaitLoseInfluence { player, then } = self.phase.clone() else {
            return Err(GameError::WrongPhase);
        };
        if actor != player {
            return Err(GameError::NotEligible);
        }
        let mut events = Vec::new();
        self.reveal_card(actor, card_index, &mut events)?;
        self.continue_after_loss(then, &mut events);
        Ok(events)
    }

    fn on_exchange_keep(
        &mut self,
        actor: PlayerId,
        keep: Vec<usize>,
    ) -> Result<Vec<Event>, GameError> {
        let Phase::AwaitExchange {
            actor: current,
            pool,
            keep: keep_count,
        } = self.phase.clone()
        else {
            return Err(GameError::WrongPhase);
        };
        if actor != current {
            return Err(GameError::NotEligible);
        }
        if keep.len() != keep_count {
            return Err(GameError::BadCard);
        }
        let mut seen = vec![false; pool.len()];
        for &idx in &keep {
            if idx >= pool.len() || seen[idx] {
                return Err(GameError::BadCard);
            }
            seen[idx] = true;
        }
        let mut kept = Vec::new();
        let mut returned = Vec::new();
        for (i, role) in pool.into_iter().enumerate() {
            if seen[i] {
                kept.push(role);
            } else {
                returned.push(role);
            }
        }
        let revealed: Vec<Card> = self.players[actor.index()]
            .cards
            .iter()
            .filter(|c| c.revealed)
            .cloned()
            .collect();
        self.players[actor.index()].cards = kept.into_iter().map(Card::hidden).collect();
        self.players[actor.index()].cards.extend(revealed);
        self.deck.extend(returned);
        self.rng.shuffle(&mut self.deck);
        let mut events = vec![Event::Exchanged { actor }];
        self.advance_turn(actor, &mut events);
        Ok(events)
    }

    fn after_action_claim_stands(
        &mut self,
        actor: PlayerId,
        action: Action,
        events: &mut Vec<Event>,
    ) {
        if action.blockable() {
            self.open_block_or_resolve(actor, action, events);
        } else {
            self.resolve_action(actor, action, events);
        }
    }

    fn open_block_or_resolve(&mut self, actor: PlayerId, action: Action, events: &mut Vec<Event>) {
        let pending = self.blockers_for(actor, &action);
        if pending.is_empty() {
            self.resolve_action(actor, action, events);
        } else {
            self.phase = Phase::AwaitBlock {
                actor,
                action,
                pending,
            };
        }
    }

    fn blockers_for(&self, actor: PlayerId, action: &Action) -> Vec<PlayerId> {
        match action {
            Action::ForeignAid => self.others_living(actor),
            Action::Steal { target } | Action::Assassinate { target } => {
                if target.index() < self.players.len() && self.players[target.index()].alive() {
                    vec![*target]
                } else {
                    vec![]
                }
            }
            _ => vec![],
        }
    }

    fn resolve_action(&mut self, actor: PlayerId, action: Action, events: &mut Vec<Event>) {
        match action {
            Action::Income => {
                self.take_from_treasury(actor, 1);
                self.advance_turn(actor, events);
            }
            Action::ForeignAid => {
                self.take_from_treasury(actor, 2);
                self.advance_turn(actor, events);
            }
            Action::Tax => {
                self.take_from_treasury(actor, 3);
                self.advance_turn(actor, events);
            }
            Action::Steal { target } => {
                if self.players[target.index()].alive() {
                    let take = self.players[target.index()].coins.min(2);
                    self.players[target.index()].coins -= take;
                    self.players[actor.index()].coins += take;
                }
                self.advance_turn(actor, events);
            }
            Action::Coup { target } | Action::Assassinate { target } => {
                if self.players[target.index()].alive() {
                    self.begin_loss(target, AfterLoss::NextTurn { actor }, events);
                } else {
                    self.advance_turn(actor, events);
                }
            }
            Action::Exchange => {
                let keep = self.players[actor.index()].live_count();
                let mut pool = self.players[actor.index()].hidden_roles();
                for _ in 0..2 {
                    if let Some(card) = self.deck.pop() {
                        pool.push(card);
                    }
                }
                self.phase = Phase::AwaitExchange { actor, pool, keep };
            }
        }
    }

    fn begin_loss(&mut self, player: PlayerId, then: AfterLoss, events: &mut Vec<Event>) {
        if player.index() >= self.players.len() || !self.players[player.index()].alive() {
            self.continue_after_loss(then, events);
            return;
        }
        let live: Vec<usize> = self.players[player.index()]
            .cards
            .iter()
            .enumerate()
            .filter(|(_, c)| !c.revealed)
            .map(|(i, _)| i)
            .collect();
        if live.len() == 1 {
            let _ = self.reveal_card(player, live[0], events);
            self.continue_after_loss(then, events);
        } else {
            self.phase = Phase::AwaitLoseInfluence { player, then };
        }
    }

    fn reveal_card(
        &mut self,
        player: PlayerId,
        card_index: usize,
        events: &mut Vec<Event>,
    ) -> Result<(), GameError> {
        let card = self.players[player.index()]
            .cards
            .get_mut(card_index)
            .ok_or(GameError::BadCard)?;
        if card.revealed {
            return Err(GameError::BadCard);
        }
        card.revealed = true;
        let role = card.role;
        events.push(Event::LostInfluence { player, role });
        if !self.players[player.index()].alive() {
            let coins = self.players[player.index()].coins;
            self.players[player.index()].coins = 0;
            self.treasury += coins as u16;
        }
        Ok(())
    }

    fn continue_after_loss(&mut self, then: AfterLoss, events: &mut Vec<Event>) {
        match then {
            AfterLoss::NextTurn { actor } => self.advance_turn(actor, events),
            AfterLoss::CancelAction { actor, refund } => {
                if refund > 0 {
                    let pay = (refund as u16).min(self.treasury) as u8;
                    self.treasury -= pay as u16;
                    self.players[actor.index()].coins =
                        self.players[actor.index()].coins.saturating_add(pay);
                }
                self.advance_turn(actor, events);
            }
            AfterLoss::ContinueAction { actor, action } => {
                if Self::target_dead(&self.players, &action) {
                    self.advance_turn(actor, events);
                } else {
                    self.after_action_claim_stands(actor, action, events);
                }
            }
            AfterLoss::ResolveAction { actor, action } => {
                if Self::target_dead(&self.players, &action) {
                    self.advance_turn(actor, events);
                } else {
                    self.resolve_action(actor, action, events);
                }
            }
            AfterLoss::BlockHolds { actor } => self.advance_turn(actor, events),
        }
    }

    fn take_from_treasury(&mut self, actor: PlayerId, want: u8) {
        let take = (want as u16).min(self.treasury) as u8;
        self.treasury -= take as u16;
        self.players[actor.index()].coins = self.players[actor.index()].coins.saturating_add(take);
    }

    fn advance_turn(&mut self, actor: PlayerId, events: &mut Vec<Event>) {
        if self.try_finish(events) {
            return;
        }
        let n = self.players.len();
        for step in 1..=n {
            let next = PlayerId(((actor.index() + step) % n) as u8);
            if self.players[next.index()].alive() {
                self.phase = Phase::AwaitAction { actor: next };
                return;
            }
        }
        self.try_finish(events);
    }

    fn check_winner(&mut self, events: &mut Vec<Event>) {
        self.try_finish(events);
    }

    fn try_finish(&mut self, events: &mut Vec<Event>) -> bool {
        let living = self.living();
        if living.len() == 1 {
            let winner = living[0];
            if !matches!(self.phase, Phase::GameOver { winner: w } if w == winner) {
                self.phase = Phase::GameOver { winner };
                events.push(Event::Won { winner });
            }
            true
        } else {
            false
        }
    }

    fn target_dead(players: &[Player], action: &Action) -> bool {
        action
            .target()
            .map(|t| t.index() >= players.len() || !players[t.index()].alive())
            .unwrap_or(false)
    }

    fn others_living(&self, actor: PlayerId) -> Vec<PlayerId> {
        self.players
            .iter()
            .filter(|p| p.alive() && p.id != actor)
            .map(|p| p.id)
            .collect()
    }
}

fn block_claim_legal(action: &Action, claim: Role) -> bool {
    match action {
        Action::ForeignAid => claim == Role::Duke,
        Action::Steal { .. } => claim == Role::Captain || claim == Role::Ambassador,
        Action::Assassinate { .. } => claim == Role::Contessa,
        _ => false,
    }
}
