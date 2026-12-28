//! Deterministic Coup-like transition generator for protocol tests and benches.
//! This is not a rules engine. It produces player-scoped views that change the
//! way a live table does: coins, hidden influence, phases, and public events.

use crate::model::{
    ActionView, CardId, ChallengeSource, EventView, PhaseView, PlayerId, PlayerView, Role,
    TableView, VisibleCard,
};

const BANK_START: u16 = 50;
const START_COINS: u8 = 2;

#[derive(Clone, Debug)]
struct Card {
    id: CardId,
    role: Role,
}

#[derive(Clone, Debug)]
struct Player {
    id: PlayerId,
    coins: u8,
    influences: Vec<Card>,
    revealed: Vec<Card>,
}

#[derive(Clone, Debug)]
enum Phase {
    AwaitAction,
    AwaitActionChallenge {
        action: ActionView,
        claimed_role: Role,
        pending: Vec<PlayerId>,
    },
    AwaitProve {
        claimant: PlayerId,
        challenger: PlayerId,
        claimed_role: Role,
        source: ChallengeSource,
        action: ActionView,
    },
    AwaitBlock {
        action: ActionView,
        pending: Vec<PlayerId>,
    },
    AwaitBlockChallenge {
        action: ActionView,
        blocker: PlayerId,
        claimed_role: Role,
        pending: Vec<PlayerId>,
    },
    AwaitLoseInfluence {
        player: PlayerId,
        then_end_turn: bool,
    },
    AwaitExchange {
        drawn: Vec<Card>,
    },
    GameOver {
        winner: PlayerId,
    },
}

#[derive(Clone, Debug)]
struct Game {
    players: Vec<Player>,
    deck: Vec<Card>,
    bank: u16,
    phase: Phase,
    actor: PlayerId,
    turn: u16,
    rng: u64,
}

/// One protocol transition: player-scoped views plus the public events.
#[derive(Clone, Debug)]
pub struct Transition {
    pub views: Vec<TableView>,
    pub events: Vec<EventView>,
}

/// Generate `count` transitions for a table with `player_count` seats.
pub fn generate_transitions(seed: u64, player_count: u8, count: usize) -> Vec<Transition> {
    assert!((2..=6).contains(&player_count));
    let mut game = Game::new(seed, player_count);
    let mut out = Vec::with_capacity(count);
    out.push(game.snapshot(vec![EventView::GameStarted {
        players: player_count,
    }]));
    while out.len() < count {
        if matches!(game.phase, Phase::GameOver { .. }) {
            game = Game::new(game.rng, player_count);
            out.push(game.snapshot(vec![EventView::GameStarted {
                players: player_count,
            }]));
            continue;
        }
        let events = game.step();
        out.push(game.snapshot(events));
    }
    out
}

impl Game {
    fn new(seed: u64, player_count: u8) -> Self {
        let mut rng = seed | 1;
        let mut deck = full_deck();
        shuffle(&mut deck, &mut rng);
        let mut players = Vec::with_capacity(player_count as usize);
        for i in 0..player_count {
            let c1 = deck.pop().unwrap();
            let c2 = deck.pop().unwrap();
            players.push(Player {
                id: PlayerId(i),
                coins: START_COINS,
                influences: vec![c1, c2],
                revealed: Vec::new(),
            });
        }
        Self {
            players,
            deck,
            bank: BANK_START - (START_COINS as u16) * (player_count as u16),
            phase: Phase::AwaitAction,
            actor: PlayerId(0),
            turn: 1,
            rng,
        }
    }

    fn snapshot(&self, events: Vec<EventView>) -> Transition {
        let views = self
            .players
            .iter()
            .map(|player| self.project(player.id))
            .collect();
        Transition { views, events }
    }

    fn project(&self, viewer: PlayerId) -> TableView {
        let players = self
            .players
            .iter()
            .map(|player| {
                let own = player.id == viewer;
                PlayerView {
                    id: player.id,
                    coins: player.coins,
                    influences: player
                        .influences
                        .iter()
                        .map(|card| {
                            if own {
                                VisibleCard::Known {
                                    id: card.id,
                                    role: card.role,
                                }
                            } else {
                                VisibleCard::Hidden
                            }
                        })
                        .collect(),
                    revealed: player
                        .revealed
                        .iter()
                        .map(|card| VisibleCard::Known {
                            id: card.id,
                            role: card.role,
                        })
                        .collect(),
                    eliminated: player.influences.is_empty(),
                }
            })
            .collect();
        TableView {
            viewer,
            players,
            deck_count: self.deck.len() as u8,
            treasury: 0,
            bank: self.bank,
            phase: self.project_phase(viewer),
            actor: self.actor,
            turn: self.turn,
        }
    }

    fn project_phase(&self, viewer: PlayerId) -> PhaseView {
        match &self.phase {
            Phase::AwaitAction => PhaseView::AwaitAction { actor: self.actor },
            Phase::AwaitActionChallenge {
                action,
                claimed_role,
                pending,
            } => PhaseView::AwaitActionChallenge {
                actor: self.actor,
                action: *action,
                claimed_role: *claimed_role,
                pending: pending.clone(),
            },
            Phase::AwaitProve {
                claimant,
                challenger,
                claimed_role,
                source,
                action,
            } => PhaseView::AwaitProve {
                claimant: *claimant,
                challenger: *challenger,
                claimed_role: *claimed_role,
                source: *source,
                action: *action,
                actor: self.actor,
            },
            Phase::AwaitBlock { action, pending } => PhaseView::AwaitBlock {
                actor: self.actor,
                action: *action,
                pending: pending.clone(),
            },
            Phase::AwaitBlockChallenge {
                action,
                blocker,
                claimed_role,
                pending,
            } => PhaseView::AwaitBlockChallenge {
                actor: self.actor,
                action: *action,
                blocker: *blocker,
                claimed_role: *claimed_role,
                pending: pending.clone(),
            },
            Phase::AwaitLoseInfluence { player, .. } => PhaseView::AwaitLoseInfluence {
                actor: self.actor,
                player: *player,
            },
            Phase::AwaitExchange { drawn } => {
                let own = viewer == self.actor;
                PhaseView::AwaitExchange {
                    actor: self.actor,
                    drawn: drawn
                        .iter()
                        .map(|card| {
                            if own {
                                VisibleCard::Known {
                                    id: card.id,
                                    role: card.role,
                                }
                            } else {
                                VisibleCard::Hidden
                            }
                        })
                        .collect(),
                    drawn_count: drawn.len() as u8,
                }
            }
            Phase::GameOver { winner } => PhaseView::GameOver { winner: *winner },
        }
    }

    fn step(&mut self) -> Vec<EventView> {
        match self.phase.clone() {
            Phase::AwaitAction => self.step_action(),
            Phase::AwaitActionChallenge {
                action,
                claimed_role,
                mut pending,
            } => self.step_challenge_window(action, claimed_role, &mut pending, true),
            Phase::AwaitProve {
                claimant,
                claimed_role,
                source,
                action,
                ..
            } => self.step_prove(claimant, claimed_role, source, action),
            Phase::AwaitBlock {
                action,
                mut pending,
            } => self.step_block_window(action, &mut pending),
            Phase::AwaitBlockChallenge {
                action,
                claimed_role,
                blocker,
                mut pending,
            } => self.step_block_challenge(action, blocker, claimed_role, &mut pending),
            Phase::AwaitLoseInfluence {
                player,
                then_end_turn,
            } => self.step_lose(player, then_end_turn),
            Phase::AwaitExchange { drawn } => self.step_exchange(drawn),
            Phase::GameOver { .. } => Vec::new(),
        }
    }

    fn step_action(&mut self) -> Vec<EventView> {
        let actor = self.actor;
        let coins = self.player(actor).coins;
        let action = if coins >= 10 {
            ActionView::Coup {
                target: self.random_opponent(actor),
            }
        } else {
            self.pick_action(actor, coins)
        };
        let mut events = vec![EventView::ActionDeclared { actor, action }];
        match action {
            ActionView::Income => {
                self.take_from_bank(actor, 1);
                events.push(EventView::Coins {
                    player: actor,
                    coins: self.player(actor).coins,
                });
                self.end_turn();
                events.push(EventView::Turn {
                    actor: self.actor,
                    turn: self.turn,
                });
            }
            ActionView::Coup { target } => {
                self.pay_bank(actor, 7);
                events.push(EventView::Coins {
                    player: actor,
                    coins: self.player(actor).coins,
                });
                self.phase = Phase::AwaitLoseInfluence {
                    player: target,
                    then_end_turn: true,
                };
            }
            ActionView::ForeignAid => {
                self.phase = Phase::AwaitBlock {
                    action,
                    pending: self.alive_except(actor),
                };
            }
            ActionView::Tax => {
                self.phase = Phase::AwaitActionChallenge {
                    action,
                    claimed_role: Role::Duke,
                    pending: self.alive_except(actor),
                };
            }
            ActionView::Assassinate { .. } => {
                self.pay_bank(actor, 3);
                events.push(EventView::Coins {
                    player: actor,
                    coins: self.player(actor).coins,
                });
                self.phase = Phase::AwaitActionChallenge {
                    action,
                    claimed_role: Role::Assassin,
                    pending: self.alive_except(actor),
                };
            }
            ActionView::Steal { .. } => {
                self.phase = Phase::AwaitActionChallenge {
                    action,
                    claimed_role: Role::Captain,
                    pending: self.alive_except(actor),
                };
            }
            ActionView::Exchange => {
                self.phase = Phase::AwaitActionChallenge {
                    action,
                    claimed_role: Role::Ambassador,
                    pending: self.alive_except(actor),
                };
            }
        }
        events
    }

    fn step_challenge_window(
        &mut self,
        action: ActionView,
        claimed_role: Role,
        pending: &mut Vec<PlayerId>,
        action_window: bool,
    ) -> Vec<EventView> {
        if pending.is_empty() {
            return if action_window {
                self.after_action_unchallenged(action)
            } else {
                self.resolve_action(action)
            };
        }
        let responder = pending.remove(0);
        if self.chance(5) {
            self.phase = Phase::AwaitProve {
                claimant: self.actor,
                challenger: responder,
                claimed_role,
                source: ChallengeSource::Action,
                action,
            };
            vec![EventView::Challenge {
                challenger: responder,
            }]
        } else {
            if action_window {
                self.phase = Phase::AwaitActionChallenge {
                    action,
                    claimed_role,
                    pending: pending.clone(),
                };
            }
            vec![EventView::Pass { player: responder }]
        }
    }

    fn after_action_unchallenged(&mut self, action: ActionView) -> Vec<EventView> {
        match action {
            ActionView::ForeignAid | ActionView::Steal { .. } | ActionView::Assassinate { .. } => {
                self.phase = Phase::AwaitBlock {
                    action,
                    pending: self.blockers_for(action),
                };
                Vec::new()
            }
            _ => self.resolve_action(action),
        }
    }

    fn step_prove(
        &mut self,
        claimant: PlayerId,
        claimed_role: Role,
        source: ChallengeSource,
        action: ActionView,
    ) -> Vec<EventView> {
        let has_role = self
            .player(claimant)
            .influences
            .iter()
            .any(|card| card.role == claimed_role);
        if has_role && self.chance(2) {
            self.replace_influence(claimant, claimed_role);
            match source {
                ChallengeSource::Action => {
                    self.phase = Phase::AwaitLoseInfluence {
                        player: self.find_last_challenger(),
                        then_end_turn: false,
                    };
                    vec![EventView::Prove {
                        claimant,
                        role: claimed_role,
                    }]
                }
                ChallengeSource::Block => {
                    self.phase = Phase::AwaitLoseInfluence {
                        player: self.actor,
                        then_end_turn: true,
                    };
                    vec![EventView::Prove {
                        claimant,
                        role: claimed_role,
                    }]
                }
            }
        } else {
            self.phase = Phase::AwaitLoseInfluence {
                player: claimant,
                then_end_turn: matches!(source, ChallengeSource::Action),
            };
            let _ = action;
            vec![EventView::Concede { claimant }]
        }
    }

    fn step_block_window(
        &mut self,
        action: ActionView,
        pending: &mut Vec<PlayerId>,
    ) -> Vec<EventView> {
        if pending.is_empty() {
            return self.resolve_action(action);
        }
        let responder = pending.remove(0);
        if self.chance(6) {
            let role = block_role(action);
            self.phase = Phase::AwaitBlockChallenge {
                action,
                blocker: responder,
                claimed_role: role,
                pending: self.alive_except(responder),
            };
            vec![EventView::Block {
                blocker: responder,
                role,
            }]
        } else {
            self.phase = Phase::AwaitBlock {
                action,
                pending: pending.clone(),
            };
            vec![EventView::Pass { player: responder }]
        }
    }

    fn step_block_challenge(
        &mut self,
        action: ActionView,
        blocker: PlayerId,
        claimed_role: Role,
        pending: &mut Vec<PlayerId>,
    ) -> Vec<EventView> {
        if pending.is_empty() {
            self.end_turn();
            return vec![EventView::Turn {
                actor: self.actor,
                turn: self.turn,
            }];
        }
        let responder = pending.remove(0);
        if self.chance(5) {
            self.phase = Phase::AwaitProve {
                claimant: blocker,
                challenger: responder,
                claimed_role,
                source: ChallengeSource::Block,
                action,
            };
            vec![EventView::Challenge {
                challenger: responder,
            }]
        } else {
            self.phase = Phase::AwaitBlockChallenge {
                action,
                blocker,
                claimed_role,
                pending: pending.clone(),
            };
            vec![EventView::Pass { player: responder }]
        }
    }

    fn step_lose(&mut self, player: PlayerId, then_end_turn: bool) -> Vec<EventView> {
        let mut events = Vec::new();
        if let Some(card) = self.lose_card(player) {
            events.push(EventView::Reveal {
                player,
                role: card.role,
            });
        }
        if let Some(winner) = self.winner() {
            self.phase = Phase::GameOver { winner };
            events.push(EventView::GameOver { winner });
            return events;
        }
        if then_end_turn {
            self.end_turn();
            events.push(EventView::Turn {
                actor: self.actor,
                turn: self.turn,
            });
        } else {
            self.phase = Phase::AwaitAction;
        }
        events
    }

    fn step_exchange(&mut self, drawn: Vec<Card>) -> Vec<EventView> {
        let actor = self.actor;
        let mut pool = self.player(actor).influences.clone();
        pool.extend(drawn);
        pool.sort_by_key(|card| card.id.0);
        let keep_n = self.player(actor).influences.len();
        let kept: Vec<Card> = pool.iter().take(keep_n).cloned().collect();
        let returned: Vec<Card> = pool.into_iter().skip(keep_n).collect();
        self.player_mut(actor).influences = kept;
        self.deck.extend(returned);
        self.end_turn();
        vec![
            EventView::Exchange { player: actor },
            EventView::Turn {
                actor: self.actor,
                turn: self.turn,
            },
        ]
    }

    fn resolve_action(&mut self, action: ActionView) -> Vec<EventView> {
        let actor = self.actor;
        let mut events = Vec::new();
        match action {
            ActionView::ForeignAid => {
                self.take_from_bank(actor, 2);
                events.push(EventView::Coins {
                    player: actor,
                    coins: self.player(actor).coins,
                });
                self.end_turn();
            }
            ActionView::Tax => {
                self.take_from_bank(actor, 3);
                events.push(EventView::Coins {
                    player: actor,
                    coins: self.player(actor).coins,
                });
                self.end_turn();
            }
            ActionView::Steal { target } => {
                let amount = self.player(target).coins.min(2);
                self.player_mut(target).coins -= amount;
                self.player_mut(actor).coins = self.player(actor).coins.saturating_add(amount);
                events.push(EventView::Coins {
                    player: actor,
                    coins: self.player(actor).coins,
                });
                events.push(EventView::Coins {
                    player: target,
                    coins: self.player(target).coins,
                });
                self.end_turn();
            }
            ActionView::Assassinate { target } => {
                self.phase = Phase::AwaitLoseInfluence {
                    player: target,
                    then_end_turn: true,
                };
                return events;
            }
            ActionView::Exchange => {
                let mut drawn = Vec::new();
                for _ in 0..2 {
                    if let Some(card) = self.deck.pop() {
                        drawn.push(card);
                    }
                }
                self.phase = Phase::AwaitExchange { drawn };
                return events;
            }
            _ => self.end_turn(),
        }
        events.push(EventView::Turn {
            actor: self.actor,
            turn: self.turn,
        });
        events
    }

    fn pick_action(&mut self, actor: PlayerId, coins: u8) -> ActionView {
        let mut choices = vec![
            ActionView::Income,
            ActionView::ForeignAid,
            ActionView::Tax,
            ActionView::Exchange,
        ];
        if coins >= 3 {
            choices.push(ActionView::Assassinate {
                target: self.random_opponent(actor),
            });
        }
        if coins >= 7 {
            choices.push(ActionView::Coup {
                target: self.random_opponent(actor),
            });
        }
        choices.push(ActionView::Steal {
            target: self.random_opponent(actor),
        });
        let idx = (self.rand() as usize) % choices.len();
        choices[idx]
    }

    fn end_turn(&mut self) {
        let n = self.players.len();
        let mut next = (self.actor.index() + 1) % n;
        for _ in 0..n {
            if !self.players[next].influences.is_empty() {
                break;
            }
            next = (next + 1) % n;
        }
        self.actor = PlayerId(next as u8);
        self.turn = self.turn.saturating_add(1);
        self.phase = Phase::AwaitAction;
    }

    fn take_from_bank(&mut self, player: PlayerId, amount: u8) {
        let take = amount.min(self.bank as u8);
        self.bank -= take as u16;
        self.player_mut(player).coins = self.player(player).coins.saturating_add(take);
    }

    fn pay_bank(&mut self, player: PlayerId, amount: u8) {
        let pay = amount.min(self.player(player).coins);
        self.player_mut(player).coins -= pay;
        self.bank += pay as u16;
    }

    fn lose_card(&mut self, player: PlayerId) -> Option<Card> {
        let p = self.player_mut(player);
        if p.influences.is_empty() {
            return None;
        }
        let card = p.influences.remove(0);
        p.revealed.push(card.clone());
        Some(card)
    }

    fn replace_influence(&mut self, player: PlayerId, role: Role) {
        if let Some(idx) = self
            .player(player)
            .influences
            .iter()
            .position(|card| card.role == role)
        {
            let old = self.player_mut(player).influences.remove(idx);
            self.deck.push(old);
            shuffle(&mut self.deck, &mut self.rng);
            if let Some(drawn) = self.deck.pop() {
                self.player_mut(player).influences.push(drawn);
            }
        }
    }

    fn winner(&self) -> Option<PlayerId> {
        let alive: Vec<_> = self
            .players
            .iter()
            .filter(|p| !p.influences.is_empty())
            .collect();
        if alive.len() == 1 {
            Some(alive[0].id)
        } else {
            None
        }
    }

    fn alive_except(&self, skip: PlayerId) -> Vec<PlayerId> {
        self.players
            .iter()
            .filter(|p| p.id != skip && !p.influences.is_empty())
            .map(|p| p.id)
            .collect()
    }

    fn blockers_for(&self, action: ActionView) -> Vec<PlayerId> {
        match action {
            ActionView::ForeignAid => self.alive_except(self.actor),
            ActionView::Steal { target } | ActionView::Assassinate { target } => {
                if self.player(target).influences.is_empty() {
                    Vec::new()
                } else {
                    vec![target]
                }
            }
            _ => Vec::new(),
        }
    }

    fn random_opponent(&mut self, actor: PlayerId) -> PlayerId {
        let options = self.alive_except(actor);
        if options.is_empty() {
            actor
        } else {
            options[(self.rand() as usize) % options.len()]
        }
    }

    fn player(&self, id: PlayerId) -> &Player {
        &self.players[id.index()]
    }

    fn player_mut(&mut self, id: PlayerId) -> &mut Player {
        &mut self.players[id.index()]
    }

    fn chance(&mut self, denom: u32) -> bool {
        self.rand() % denom == 0
    }

    fn rand(&mut self) -> u32 {
        self.rng = self.rng.wrapping_mul(6364136223846793005).wrapping_add(1);
        (self.rng >> 32) as u32
    }

    fn find_last_challenger(&self) -> PlayerId {
        self.alive_except(self.actor)
            .first()
            .copied()
            .unwrap_or(self.actor)
    }
}

fn block_role(action: ActionView) -> Role {
    match action {
        ActionView::ForeignAid => Role::Duke,
        ActionView::Assassinate { .. } => Role::Contessa,
        ActionView::Steal { .. } => Role::Captain,
        _ => Role::Duke,
    }
}

fn full_deck() -> Vec<Card> {
    let mut deck = Vec::with_capacity(15);
    let mut id = 0u8;
    for role in Role::ALL {
        for _ in 0..3 {
            deck.push(Card {
                id: CardId(id),
                role,
            });
            id += 1;
        }
    }
    deck
}

fn shuffle(deck: &mut [Card], rng: &mut u64) {
    for i in (1..deck.len()).rev() {
        *rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
        let j = ((*rng >> 32) as usize) % (i + 1);
        deck.swap(i, j);
    }
}
