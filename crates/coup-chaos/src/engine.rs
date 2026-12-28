use serde::{Deserialize, Serialize};

use crate::protocol::PublicPlayer;
use crate::rng::Rng;

pub const BANK: u16 = 50;
pub const ROLE_COPIES: u8 = 3;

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
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Card {
    pub id: u8,
    pub role: Role,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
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
    pub fn actor_claim(&self) -> Option<Role> {
        match self {
            Action::Tax => Some(Role::Duke),
            Action::Assassinate { .. } => Some(Role::Assassin),
            Action::Steal { .. } => Some(Role::Captain),
            Action::Exchange => Some(Role::Ambassador),
            _ => None,
        }
    }

    pub fn target(&self) -> Option<u8> {
        match self {
            Action::Coup { target } | Action::Assassinate { target } | Action::Steal { target } => {
                Some(*target)
            }
            _ => None,
        }
    }

    pub fn is_blockable(&self) -> bool {
        matches!(
            self,
            Action::ForeignAid | Action::Assassinate { .. } | Action::Steal { .. }
        )
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Command {
    Income,
    ForeignAid,
    Coup { target: u8 },
    Tax,
    Assassinate { target: u8 },
    Steal { target: u8 },
    Exchange,
    Pass,
    Challenge,
    Block { claim: Role },
    Prove { index: usize },
    Concede,
    Reveal { index: usize },
    ReturnCards { indices: Vec<usize> },
}

impl Command {
    pub fn to_action(&self) -> Option<Action> {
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

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "phase", rename_all = "camelCase")]
pub enum Phase {
    Lobby,
    AwaitAction {
        actor: u8,
    },
    AwaitActionChallenge {
        actor: u8,
        action: Action,
        pending: Vec<u8>,
    },
    AwaitProve {
        claimant: u8,
        claim: Role,
        challenger: u8,
        source: ClaimSource,
    },
    AwaitBlock {
        actor: u8,
        action: Action,
        pending: Vec<u8>,
    },
    AwaitBlockChallenge {
        actor: u8,
        action: Action,
        blocker: u8,
        claim: Role,
        pending: Vec<u8>,
    },
    AwaitLoseInfluence {
        player: u8,
        then: Continuation,
    },
    AwaitExchange {
        actor: u8,
        drawn: Vec<Card>,
    },
    GameOver {
        winner: u8,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "source", rename_all = "camelCase")]
pub enum ClaimSource {
    Action {
        actor: u8,
        action: Action,
    },
    Block {
        actor: u8,
        action: Action,
        blocker: u8,
        claim: Role,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "then", rename_all = "camelCase")]
pub enum Continuation {
    NextTurn,
    CancelAction { refund: u8 },
    AfterActionChallengeHolds { actor: u8, action: Action },
    AfterBlockChallengeFails { actor: u8, action: Action },
    AssassinationContinues { actor: u8, target: u8 },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Player {
    pub id: u8,
    pub name: String,
    pub coins: u8,
    pub hidden: Vec<Card>,
    pub revealed: Vec<Card>,
}

impl Player {
    pub fn alive(&self) -> bool {
        !self.hidden.is_empty()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Game {
    pub seed: u64,
    pub players: Vec<Player>,
    pub deck: Vec<Card>,
    pub treasury: u16,
    pub phase: Phase,
    pub turn: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerView {
    pub you: u8,
    pub phase: PhaseView,
    pub players: Vec<ViewPlayer>,
    pub legal_moves: Vec<Command>,
    pub deck_size: usize,
    pub treasury: u16,
    pub winner: Option<u8>,
    pub exchange_cards: Option<Vec<Card>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ViewPlayer {
    pub id: u8,
    pub name: String,
    pub coins: u8,
    pub hidden_count: u8,
    pub hidden: Option<Vec<Card>>,
    pub revealed: Vec<Role>,
    pub alive: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "phase", rename_all = "camelCase")]
pub enum PhaseView {
    Lobby,
    AwaitAction {
        actor: u8,
    },
    AwaitActionChallenge {
        actor: u8,
        action: Action,
        pending: Vec<u8>,
    },
    AwaitProve {
        claimant: u8,
        claim: Role,
        challenger: u8,
    },
    AwaitBlock {
        actor: u8,
        action: Action,
        pending: Vec<u8>,
    },
    AwaitBlockChallenge {
        actor: u8,
        action: Action,
        blocker: u8,
        claim: Role,
        pending: Vec<u8>,
    },
    AwaitLoseInfluence {
        player: u8,
    },
    AwaitExchange {
        actor: u8,
    },
    GameOver {
        winner: u8,
    },
}

impl Game {
    pub fn new(names: &[String], seed: u64) -> Result<Self, String> {
        let n = names.len();
        if !(2..=6).contains(&n) {
            return Err("Coup requires 2 to 6 players".into());
        }
        let mut rng = Rng::new(seed);
        let mut deck = Vec::with_capacity(15);
        let mut id = 0u8;
        for role in Role::ALL {
            for _ in 0..ROLE_COPIES {
                deck.push(Card { id, role });
                id += 1;
            }
        }
        rng.shuffle(&mut deck);

        let mut players = Vec::with_capacity(n);
        for (i, name) in names.iter().enumerate() {
            let hidden = vec![deck.pop().unwrap(), deck.pop().unwrap()];
            players.push(Player {
                id: i as u8,
                name: name.clone(),
                coins: 0,
                hidden,
                revealed: Vec::new(),
            });
        }

        let mut treasury = BANK;
        if n == 2 {
            players[0].coins = 1;
            players[1].coins = 2;
            treasury -= 3;
        } else {
            for p in &mut players {
                p.coins = 2;
                treasury -= 2;
            }
        }

        Ok(Self {
            seed,
            players,
            deck,
            treasury,
            phase: Phase::AwaitAction { actor: 0 },
            turn: 0,
        })
    }

    pub fn winner(&self) -> Option<u8> {
        match self.phase {
            Phase::GameOver { winner } => Some(winner),
            _ => None,
        }
    }

    pub fn living_ids(&self) -> Vec<u8> {
        self.players
            .iter()
            .filter(|p| p.alive())
            .map(|p| p.id)
            .collect()
    }

    pub fn apply(&mut self, player: u8, cmd: Command) -> Result<(), String> {
        if player as usize >= self.players.len() {
            return Err("unknown player".into());
        }
        match self.phase.clone() {
            Phase::Lobby => Err("game has not started".into()),
            Phase::GameOver { .. } => Err("game is over".into()),
            Phase::AwaitAction { actor } => self.apply_action(player, actor, cmd),
            Phase::AwaitActionChallenge {
                actor,
                action,
                pending,
            } => self.apply_action_challenge(player, actor, action, pending, cmd),
            Phase::AwaitProve {
                claimant,
                claim,
                challenger,
                source,
            } => self.apply_prove(player, claimant, claim, challenger, source, cmd),
            Phase::AwaitBlock {
                actor,
                action,
                pending,
            } => self.apply_block(player, actor, action, pending, cmd),
            Phase::AwaitBlockChallenge {
                actor,
                action,
                blocker,
                claim,
                pending,
            } => self.apply_block_challenge(player, actor, action, blocker, claim, pending, cmd),
            Phase::AwaitLoseInfluence {
                player: loser,
                then,
            } => self.apply_reveal(player, loser, then, cmd),
            Phase::AwaitExchange { actor, drawn } => self.apply_exchange(player, actor, drawn, cmd),
        }?;
        self.finish_if_won();
        self.check_invariants()?;
        Ok(())
    }

    fn apply_action(&mut self, player: u8, actor: u8, cmd: Command) -> Result<(), String> {
        if player != actor {
            return Err("not your turn".into());
        }
        if !self.players[actor as usize].alive() {
            return Err("eliminated players cannot act".into());
        }
        let action = cmd
            .to_action()
            .ok_or_else(|| "expected an action".to_string())?;
        self.validate_action(actor, &action)?;
        match &action {
            Action::Income => {
                self.take_from_treasury(actor, 1);
                self.advance_turn();
            }
            Action::Coup { target } => {
                self.players[actor as usize].coins -= 7;
                self.treasury += 7;
                self.require_lose(*target, Continuation::NextTurn);
            }
            Action::ForeignAid => {
                self.phase = Phase::AwaitBlock {
                    actor,
                    action,
                    pending: self.others_living(actor),
                };
            }
            Action::Tax | Action::Assassinate { .. } | Action::Steal { .. } | Action::Exchange => {
                if matches!(action, Action::Assassinate { .. }) {
                    self.players[actor as usize].coins -= 3;
                    self.treasury += 3;
                }
                self.phase = Phase::AwaitActionChallenge {
                    actor,
                    action,
                    pending: self.others_living(actor),
                };
            }
        }
        Ok(())
    }

    fn apply_action_challenge(
        &mut self,
        player: u8,
        actor: u8,
        action: Action,
        pending: Vec<u8>,
        cmd: Command,
    ) -> Result<(), String> {
        if !pending.contains(&player) {
            return Err("you cannot respond to this challenge window".into());
        }
        match cmd {
            Command::Pass => {
                let pending: Vec<u8> = pending.into_iter().filter(|p| *p != player).collect();
                if pending.is_empty() {
                    self.after_action_claim_holds(actor, action);
                } else {
                    self.phase = Phase::AwaitActionChallenge {
                        actor,
                        action,
                        pending,
                    };
                }
                Ok(())
            }
            Command::Challenge => {
                let claim = action.actor_claim().ok_or("action cannot be challenged")?;
                self.phase = Phase::AwaitProve {
                    claimant: actor,
                    claim,
                    challenger: player,
                    source: ClaimSource::Action { actor, action },
                };
                Ok(())
            }
            _ => Err("expected pass or challenge".into()),
        }
    }

    fn apply_prove(
        &mut self,
        player: u8,
        claimant: u8,
        claim: Role,
        challenger: u8,
        source: ClaimSource,
        cmd: Command,
    ) -> Result<(), String> {
        if player != claimant {
            return Err("only the claimant can prove or concede".into());
        }
        match cmd {
            Command::Prove { index } => {
                let card = self.players[claimant as usize]
                    .hidden
                    .get(index)
                    .cloned()
                    .ok_or("invalid card index")?;
                if card.role != claim {
                    return Err("that card does not prove the claim".into());
                }
                self.replace_proved_card(claimant, index);
                let then = match source {
                    ClaimSource::Action { actor, action } => {
                        Continuation::AfterActionChallengeHolds { actor, action }
                    }
                    ClaimSource::Block { .. } => Continuation::CancelAction { refund: 0 },
                };
                self.require_lose(challenger, then);
                Ok(())
            }
            Command::Concede => {
                let then = match source {
                    ClaimSource::Action { action, .. } => {
                        if matches!(action, Action::Assassinate { .. }) {
                            // Refund before influence loss so a lethal concede
                            // still returns the paid coins to the treasury.
                            self.refund_actor(3);
                        }
                        Continuation::CancelAction { refund: 0 }
                    }
                    ClaimSource::Block { actor, action, .. } => {
                        if matches!(action, Action::Assassinate { .. }) {
                            Continuation::AssassinationContinues {
                                actor,
                                target: claimant,
                            }
                        } else {
                            Continuation::AfterBlockChallengeFails { actor, action }
                        }
                    }
                };
                self.require_lose(claimant, then);
                Ok(())
            }
            _ => Err("expected prove or concede".into()),
        }
    }

    fn apply_block(
        &mut self,
        player: u8,
        actor: u8,
        action: Action,
        pending: Vec<u8>,
        cmd: Command,
    ) -> Result<(), String> {
        if !pending.contains(&player) {
            return Err("you cannot respond to this block window".into());
        }
        match cmd {
            Command::Pass => {
                let pending: Vec<u8> = pending.into_iter().filter(|p| *p != player).collect();
                if pending.is_empty() {
                    self.resolve_action(actor, action);
                } else {
                    self.phase = Phase::AwaitBlock {
                        actor,
                        action,
                        pending,
                    };
                }
                Ok(())
            }
            Command::Block { claim } => {
                self.validate_block(player, &action, claim)?;
                self.phase = Phase::AwaitBlockChallenge {
                    actor,
                    action,
                    blocker: player,
                    claim,
                    pending: self.others_living(player),
                };
                Ok(())
            }
            _ => Err("expected pass or block".into()),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn apply_block_challenge(
        &mut self,
        player: u8,
        actor: u8,
        action: Action,
        blocker: u8,
        claim: Role,
        pending: Vec<u8>,
        cmd: Command,
    ) -> Result<(), String> {
        if !pending.contains(&player) {
            return Err("you cannot respond to this block challenge window".into());
        }
        match cmd {
            Command::Pass => {
                let pending: Vec<u8> = pending.into_iter().filter(|p| *p != player).collect();
                if pending.is_empty() {
                    self.advance_turn();
                } else {
                    self.phase = Phase::AwaitBlockChallenge {
                        actor,
                        action,
                        blocker,
                        claim,
                        pending,
                    };
                }
                Ok(())
            }
            Command::Challenge => {
                self.phase = Phase::AwaitProve {
                    claimant: blocker,
                    claim,
                    challenger: player,
                    source: ClaimSource::Block {
                        actor,
                        action,
                        blocker,
                        claim,
                    },
                };
                Ok(())
            }
            _ => Err("expected pass or challenge".into()),
        }
    }

    fn apply_reveal(
        &mut self,
        player: u8,
        loser: u8,
        then: Continuation,
        cmd: Command,
    ) -> Result<(), String> {
        if player != loser {
            return Err("only the losing player can reveal".into());
        }
        let Command::Reveal { index } = cmd else {
            return Err("expected reveal".into());
        };
        self.reveal_card(loser, index)?;
        self.continue_after(then);
        Ok(())
    }

    fn apply_exchange(
        &mut self,
        player: u8,
        actor: u8,
        drawn: Vec<Card>,
        cmd: Command,
    ) -> Result<(), String> {
        if player != actor {
            return Err("only the exchanging player can return cards".into());
        }
        let Command::ReturnCards { indices } = cmd else {
            return Err("expected returnCards".into());
        };
        let mut hand = self.players[actor as usize].hidden.clone();
        hand.extend(drawn);
        let keep_count = self.players[actor as usize].hidden.len();
        if indices.len() != 2 {
            return Err("exchange must return exactly 2 cards".into());
        }
        let mut uniq = indices.clone();
        uniq.sort_unstable();
        uniq.dedup();
        if uniq.len() != 2 || uniq.iter().any(|i| *i >= hand.len()) {
            return Err("invalid exchange indices".into());
        }
        if hand.len() - 2 != keep_count {
            return Err("exchange hand size mismatch".into());
        }
        let mut kept = Vec::new();
        for (i, card) in hand.into_iter().enumerate() {
            if indices.contains(&i) {
                self.deck.push(card);
            } else {
                kept.push(card);
            }
        }
        self.players[actor as usize].hidden = kept;
        let mut rng = Rng::new(self.seed ^ (self.turn as u64) ^ 0x9e37);
        rng.shuffle(&mut self.deck);
        self.advance_turn();
        Ok(())
    }

    fn validate_action(&self, actor: u8, action: &Action) -> Result<(), String> {
        let p = &self.players[actor as usize];
        if p.coins >= 10 && !matches!(action, Action::Coup { .. }) {
            return Err("must coup with 10 or more coins".into());
        }
        match action {
            Action::Coup { target } => {
                if p.coins < 7 {
                    return Err("coup costs 7".into());
                }
                self.require_living_opponent(actor, *target)?;
            }
            Action::Assassinate { target } => {
                if p.coins < 3 {
                    return Err("assassinate costs 3".into());
                }
                self.require_living_opponent(actor, *target)?;
            }
            Action::Steal { target } => {
                self.require_living_opponent(actor, *target)?;
            }
            _ => {}
        }
        Ok(())
    }

    fn validate_block(&self, player: u8, action: &Action, claim: Role) -> Result<(), String> {
        match action {
            Action::ForeignAid => {
                if claim != Role::Duke {
                    return Err("foreign aid is blocked by duke".into());
                }
            }
            Action::Steal { target } => {
                if player != *target {
                    return Err("only the steal target can block".into());
                }
                if claim != Role::Captain && claim != Role::Ambassador {
                    return Err("steal is blocked by captain or ambassador".into());
                }
            }
            Action::Assassinate { target } => {
                if player != *target {
                    return Err("only the assassination target can block".into());
                }
                if claim != Role::Contessa {
                    return Err("assassinate is blocked by contessa".into());
                }
            }
            _ => return Err("action cannot be blocked".into()),
        }
        Ok(())
    }

    fn after_action_claim_holds(&mut self, actor: u8, action: Action) {
        if action.is_blockable() {
            let pending = self.block_pending(actor, &action);
            if pending.is_empty() {
                self.resolve_action(actor, action);
            } else {
                self.phase = Phase::AwaitBlock {
                    actor,
                    action,
                    pending,
                };
            }
        } else {
            self.resolve_action(actor, action);
        }
    }

    fn resolve_action(&mut self, actor: u8, action: Action) {
        match action {
            Action::Income => {
                self.take_from_treasury(actor, 1);
                self.advance_turn();
            }
            Action::ForeignAid => {
                self.take_from_treasury(actor, 2);
                self.advance_turn();
            }
            Action::Tax => {
                self.take_from_treasury(actor, 3);
                self.advance_turn();
            }
            Action::Coup { target } | Action::Assassinate { target } => {
                if self.players[target as usize].alive() {
                    self.require_lose(target, Continuation::NextTurn);
                } else {
                    self.advance_turn();
                }
            }
            Action::Steal { target } => {
                if self.players[target as usize].alive() {
                    let stolen = self.players[target as usize].coins.min(2);
                    self.players[target as usize].coins -= stolen;
                    self.players[actor as usize].coins += stolen;
                }
                self.advance_turn();
            }
            Action::Exchange => {
                let mut drawn = Vec::new();
                for _ in 0..2 {
                    if let Some(card) = self.deck.pop() {
                        drawn.push(card);
                    }
                }
                self.phase = Phase::AwaitExchange { actor, drawn };
            }
        }
    }

    fn continue_after(&mut self, then: Continuation) {
        if self.living_ids().len() <= 1 {
            self.finish_if_won();
            return;
        }
        match then {
            Continuation::NextTurn => self.advance_turn(),
            Continuation::CancelAction { refund } => {
                if refund > 0 {
                    self.refund_actor(refund);
                }
                self.advance_turn();
            }
            Continuation::AfterActionChallengeHolds { actor, action } => {
                if !self.players[actor as usize].alive() {
                    self.advance_turn();
                } else {
                    self.after_action_claim_holds(actor, action);
                }
            }
            Continuation::AfterBlockChallengeFails { actor, action } => {
                if !self.players[actor as usize].alive() {
                    self.advance_turn();
                } else {
                    self.resolve_action(actor, action);
                }
            }
            Continuation::AssassinationContinues { actor, target } => {
                if self.players[target as usize].alive() {
                    self.require_lose(target, Continuation::NextTurn);
                } else {
                    let _ = actor;
                    self.advance_turn();
                }
            }
        }
    }

    fn require_lose(&mut self, player: u8, then: Continuation) {
        if !self.players[player as usize].alive() {
            self.continue_after(then);
            return;
        }
        if self.players[player as usize].hidden.len() == 1 {
            let _ = self.reveal_card(player, 0);
            self.continue_after(then);
        } else {
            self.phase = Phase::AwaitLoseInfluence { player, then };
        }
    }

    fn reveal_card(&mut self, player: u8, index: usize) -> Result<(), String> {
        let p = &mut self.players[player as usize];
        if index >= p.hidden.len() {
            return Err("invalid reveal index".into());
        }
        let card = p.hidden.remove(index);
        p.revealed.push(card);
        if !p.alive() {
            self.treasury += p.coins as u16;
            p.coins = 0;
        }
        Ok(())
    }

    fn replace_proved_card(&mut self, player: u8, index: usize) {
        let card = self.players[player as usize].hidden.remove(index);
        self.deck.push(card);
        let mut rng = Rng::new(self.seed ^ ((self.turn as u64) << 8) ^ (player as u64) ^ 0x51ed);
        rng.shuffle(&mut self.deck);
        if let Some(drawn) = self.deck.pop() {
            self.players[player as usize].hidden.push(drawn);
        }
    }

    fn take_from_treasury(&mut self, player: u8, amount: u8) {
        let take = (amount as u16).min(self.treasury) as u8;
        self.treasury -= take as u16;
        self.players[player as usize].coins =
            self.players[player as usize].coins.saturating_add(take);
    }

    fn refund_actor(&mut self, amount: u8) {
        let actor = self.turn;
        let pay = (amount as u16).min(self.treasury) as u8;
        self.treasury -= pay as u16;
        self.players[actor as usize].coins = self.players[actor as usize].coins.saturating_add(pay);
    }

    fn advance_turn(&mut self) {
        if self.living_ids().len() <= 1 {
            self.finish_if_won();
            return;
        }
        let n = self.players.len() as u8;
        let mut next = (self.turn + 1) % n;
        for _ in 0..n {
            if self.players[next as usize].alive() {
                self.turn = next;
                self.phase = Phase::AwaitAction { actor: next };
                return;
            }
            next = (next + 1) % n;
        }
        self.finish_if_won();
    }

    fn finish_if_won(&mut self) {
        let living = self.living_ids();
        if living.len() == 1 {
            if let Phase::AwaitExchange { drawn, .. } = &self.phase {
                self.deck.extend(drawn.clone());
            }
            self.phase = Phase::GameOver { winner: living[0] };
        }
    }

    fn others_living(&self, player: u8) -> Vec<u8> {
        self.players
            .iter()
            .filter(|p| p.alive() && p.id != player)
            .map(|p| p.id)
            .collect()
    }

    fn block_pending(&self, actor: u8, action: &Action) -> Vec<u8> {
        match action {
            Action::ForeignAid => self.others_living(actor),
            Action::Steal { target } | Action::Assassinate { target } => {
                if self.players[*target as usize].alive() {
                    vec![*target]
                } else {
                    Vec::new()
                }
            }
            _ => Vec::new(),
        }
    }

    fn require_living_opponent(&self, actor: u8, target: u8) -> Result<(), String> {
        if target == actor {
            return Err("cannot target yourself".into());
        }
        let Some(p) = self.players.get(target as usize) else {
            return Err("unknown target".into());
        };
        if !p.alive() {
            return Err("target is eliminated".into());
        }
        Ok(())
    }

    pub fn legal_moves(&self, player: u8) -> Vec<Command> {
        if player as usize >= self.players.len() {
            return Vec::new();
        }
        match &self.phase {
            Phase::Lobby | Phase::GameOver { .. } => Vec::new(),
            Phase::AwaitAction { actor } => {
                if *actor != player || !self.players[player as usize].alive() {
                    return Vec::new();
                }
                self.legal_actions(player)
            }
            Phase::AwaitActionChallenge { pending, .. }
            | Phase::AwaitBlockChallenge { pending, .. } => {
                if pending.contains(&player) {
                    vec![Command::Pass, Command::Challenge]
                } else {
                    Vec::new()
                }
            }
            Phase::AwaitProve {
                claimant, claim, ..
            } => {
                if *claimant != player {
                    return Vec::new();
                }
                let mut moves = vec![Command::Concede];
                for (i, card) in self.players[player as usize].hidden.iter().enumerate() {
                    if card.role == *claim {
                        moves.push(Command::Prove { index: i });
                    }
                }
                moves
            }
            Phase::AwaitBlock {
                action, pending, ..
            } => {
                if !pending.contains(&player) {
                    return Vec::new();
                }
                let mut moves = vec![Command::Pass];
                match action {
                    Action::ForeignAid => moves.push(Command::Block { claim: Role::Duke }),
                    Action::Steal { .. } => {
                        moves.push(Command::Block {
                            claim: Role::Captain,
                        });
                        moves.push(Command::Block {
                            claim: Role::Ambassador,
                        });
                    }
                    Action::Assassinate { .. } => {
                        moves.push(Command::Block {
                            claim: Role::Contessa,
                        });
                    }
                    _ => {}
                }
                moves
            }
            Phase::AwaitLoseInfluence { player: loser, .. } => {
                if *loser != player {
                    return Vec::new();
                }
                (0..self.players[player as usize].hidden.len())
                    .map(|index| Command::Reveal { index })
                    .collect()
            }
            Phase::AwaitExchange { actor, drawn } => {
                if *actor != player {
                    return Vec::new();
                }
                let hand_len = self.players[player as usize].hidden.len() + drawn.len();
                let mut moves = Vec::new();
                for i in 0..hand_len {
                    for j in (i + 1)..hand_len {
                        moves.push(Command::ReturnCards {
                            indices: vec![i, j],
                        });
                    }
                }
                moves
            }
        }
    }

    fn legal_actions(&self, player: u8) -> Vec<Command> {
        let p = &self.players[player as usize];
        let opponents: Vec<u8> = self.others_living(player);
        if p.coins >= 10 {
            return opponents
                .into_iter()
                .map(|target| Command::Coup { target })
                .collect();
        }
        let mut moves = vec![
            Command::Income,
            Command::ForeignAid,
            Command::Tax,
            Command::Exchange,
        ];
        if p.coins >= 7 {
            for t in &opponents {
                moves.push(Command::Coup { target: *t });
            }
        }
        if p.coins >= 3 {
            for t in &opponents {
                moves.push(Command::Assassinate { target: *t });
            }
        }
        for t in opponents {
            moves.push(Command::Steal { target: t });
        }
        moves
    }

    pub fn project(&self, viewer: u8) -> PlayerView {
        let players = self
            .players
            .iter()
            .map(|p| ViewPlayer {
                id: p.id,
                name: p.name.clone(),
                coins: p.coins,
                hidden_count: p.hidden.len() as u8,
                hidden: if p.id == viewer {
                    Some(p.hidden.clone())
                } else {
                    None
                },
                revealed: p.revealed.iter().map(|c| c.role).collect(),
                alive: p.alive(),
            })
            .collect();
        let phase = match &self.phase {
            Phase::Lobby => PhaseView::Lobby,
            Phase::AwaitAction { actor } => PhaseView::AwaitAction { actor: *actor },
            Phase::AwaitActionChallenge {
                actor,
                action,
                pending,
            } => PhaseView::AwaitActionChallenge {
                actor: *actor,
                action: action.clone(),
                pending: pending.clone(),
            },
            Phase::AwaitProve {
                claimant,
                claim,
                challenger,
                ..
            } => PhaseView::AwaitProve {
                claimant: *claimant,
                claim: *claim,
                challenger: *challenger,
            },
            Phase::AwaitBlock {
                actor,
                action,
                pending,
            } => PhaseView::AwaitBlock {
                actor: *actor,
                action: action.clone(),
                pending: pending.clone(),
            },
            Phase::AwaitBlockChallenge {
                actor,
                action,
                blocker,
                claim,
                pending,
            } => PhaseView::AwaitBlockChallenge {
                actor: *actor,
                action: action.clone(),
                blocker: *blocker,
                claim: *claim,
                pending: pending.clone(),
            },
            Phase::AwaitLoseInfluence { player, .. } => {
                PhaseView::AwaitLoseInfluence { player: *player }
            }
            Phase::AwaitExchange { actor, .. } => PhaseView::AwaitExchange { actor: *actor },
            Phase::GameOver { winner } => PhaseView::GameOver { winner: *winner },
        };
        let exchange_cards = match &self.phase {
            Phase::AwaitExchange { actor, drawn } if *actor == viewer => {
                let mut cards = self.players[viewer as usize].hidden.clone();
                cards.extend(drawn.clone());
                Some(cards)
            }
            _ => None,
        };
        PlayerView {
            you: viewer,
            phase,
            players,
            legal_moves: self.legal_moves(viewer),
            deck_size: self.deck.len(),
            treasury: self.treasury,
            winner: self.winner(),
            exchange_cards,
        }
    }

    pub fn public_players(&self, connected: &[bool]) -> Vec<PublicPlayer> {
        self.players
            .iter()
            .map(|p| PublicPlayer {
                id: p.id,
                name: p.name.clone(),
                coins: p.coins,
                hidden_count: p.hidden.len() as u8,
                revealed: p.revealed.iter().map(|c| c.role).collect(),
                alive: p.alive(),
                connected: connected.get(p.id as usize).copied().unwrap_or(false),
            })
            .collect()
    }

    pub fn check_invariants(&self) -> Result<(), String> {
        let n = self.players.len();
        if !(2..=6).contains(&n) {
            return Err("player count out of range".into());
        }
        let mut cards = Vec::new();
        for p in &self.players {
            if p.hidden.len() > 2 {
                return Err(format!("player {} has too many hidden cards", p.id));
            }
            if p.hidden.len() + p.revealed.len() > 2 {
                return Err(format!("player {} has too many total cards", p.id));
            }
            cards.extend(p.hidden.iter().cloned());
            cards.extend(p.revealed.iter().cloned());
            if !p.alive() && p.coins != 0 {
                return Err(format!("eliminated player {} still holds coins", p.id));
            }
        }
        cards.extend(self.deck.iter().cloned());
        if let Phase::AwaitExchange { drawn, .. } = &self.phase {
            cards.extend(drawn.iter().cloned());
        }
        if cards.len() != 15 {
            return Err(format!(
                "card partition size is {}, expected 15",
                cards.len()
            ));
        }
        let mut ids: Vec<u8> = cards.iter().map(|c| c.id).collect();
        ids.sort_unstable();
        ids.dedup();
        if ids.len() != 15 {
            return Err("duplicate card ids".into());
        }
        for role in Role::ALL {
            let count = cards.iter().filter(|c| c.role == role).count();
            if count != ROLE_COPIES as usize {
                return Err(format!("role {role:?} count is {count}, expected 3"));
            }
        }
        let coins: u16 = self.players.iter().map(|p| p.coins as u16).sum::<u16>() + self.treasury;
        if coins != BANK {
            return Err(format!("coin conservation failed: {coins} != {BANK}"));
        }
        match &self.phase {
            Phase::GameOver { winner } => {
                let living = self.living_ids();
                if living != vec![*winner] {
                    return Err("game over winner mismatch".into());
                }
            }
            Phase::Lobby => {}
            _ => {
                if self.living_ids().len() < 2 {
                    return Err("non-terminal state with fewer than 2 living players".into());
                }
                let mut any_legal = false;
                for p in &self.players {
                    if !self.legal_moves(p.id).is_empty() {
                        any_legal = true;
                        break;
                    }
                }
                if !any_legal {
                    return Err("non-terminal state has no legal commands".into());
                }
            }
        }
        Ok(())
    }
}

pub fn play_random_game(player_count: usize, seed: u64) -> Result<Game, String> {
    let names: Vec<String> = (0..player_count).map(|i| format!("p{i}")).collect();
    let mut game = Game::new(&names, seed)?;
    let mut rng = Rng::new(seed ^ 0xC0FFEE);
    for step in 0..8_000 {
        if game.winner().is_some() {
            game.check_invariants()?;
            return Ok(game);
        }
        let mut actors: Vec<(u8, Command)> = Vec::new();
        for p in 0..player_count as u8 {
            for cmd in game.legal_moves(p) {
                actors.push((p, cmd));
            }
        }
        if actors.is_empty() {
            return Err(format!("deadlock at step {step}: no legal moves"));
        }
        let (player, cmd) = actors[(rng.next_u64() as usize) % actors.len()].clone();
        game.apply(player, cmd)
            .map_err(|e| format!("illegal random move at step {step}: {e}"))?;
    }
    Err("game exceeded 8000 steps".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_player_starting_coins() {
        let game = Game::new(&["a".into(), "b".into()], 1).unwrap();
        assert_eq!(game.players[0].coins, 1);
        assert_eq!(game.players[1].coins, 2);
        game.check_invariants().unwrap();
    }

    #[test]
    fn three_player_starting_coins() {
        let game = Game::new(&["a".into(), "b".into(), "c".into()], 2).unwrap();
        assert!(game.players.iter().all(|p| p.coins == 2));
        game.check_invariants().unwrap();
    }

    #[test]
    fn income_advances_turn() {
        let mut game = Game::new(&["a".into(), "b".into()], 3).unwrap();
        game.apply(0, Command::Income).unwrap();
        assert_eq!(game.players[0].coins, 2);
        match game.phase {
            Phase::AwaitAction { actor } => assert_eq!(actor, 1),
            other => panic!("unexpected phase {other:?}"),
        }
    }

    #[test]
    fn must_coup_at_ten() {
        let mut game = Game::new(&["a".into(), "b".into()], 4).unwrap();
        game.players[0].coins = 10;
        game.treasury -= 9;
        assert!(game.apply(0, Command::Income).is_err());
        game.apply(0, Command::Coup { target: 1 }).unwrap();
    }

    #[test]
    fn projection_hides_foreign_cards() {
        let game = Game::new(&["a".into(), "b".into()], 5).unwrap();
        let view = game.project(0);
        assert!(view.players[0].hidden.is_some());
        assert!(view.players[1].hidden.is_none());
        let json = serde_json::to_value(&view).unwrap();
        let foreign_hidden = json["players"][1].get("hidden").unwrap();
        assert!(foreign_hidden.is_null());
        for card in &game.players[1].hidden {
            let leaked = json["players"].as_array().unwrap().iter().any(|p| {
                p.get("hidden")
                    .and_then(|h| h.as_array())
                    .map(|cards| {
                        cards
                            .iter()
                            .any(|c| c.get("id").and_then(|id| id.as_u64()) == Some(card.id as u64))
                    })
                    .unwrap_or(false)
            });
            assert!(!leaked, "projection leaked hidden card {}", card.id);
        }
    }

    #[test]
    fn random_games_complete_for_each_player_count() {
        for n in 2..=6 {
            for seed in 0..20 {
                let game = play_random_game(n, seed * 17 + n as u64).unwrap();
                assert!(game.winner().is_some());
                game.check_invariants().unwrap();
            }
        }
    }
}
