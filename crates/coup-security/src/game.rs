use crate::error::SecurityError;
use crate::protocol::{ActionKind, GameCommand, PublicCard, Role};
use crate::tokens::card_id;

#[derive(Debug, Clone)]
pub struct Card {
    pub id: String,
    pub role: Role,
}

#[derive(Debug, Clone)]
pub struct Player {
    pub id: String,
    pub name: String,
    pub coins: i32,
    pub hand: Vec<Card>,
    pub revealed: Vec<Card>,
}

impl Player {
    pub fn alive(&self) -> bool {
        !self.hand.is_empty()
    }
}

#[derive(Debug, Clone)]
pub enum Phase {
    Lobby,
    AwaitingAction {
        actor_id: String,
    },
    AwaitingResponse {
        actor_id: String,
        action: ActionKind,
        target_id: Option<String>,
        claim: Option<Role>,
        waiting: Vec<String>,
        block: Option<PendingBlock>,
    },
    AwaitingInfluence {
        player_id: String,
        resume_actor: String,
    },
    GameOver {
        winner_id: String,
    },
}

#[derive(Debug, Clone)]
pub struct PendingBlock {
    pub blocker_id: String,
    pub role: Role,
}

#[derive(Debug, Clone)]
pub struct Game {
    pub players: Vec<Player>,
    pub deck: Vec<Card>,
    pub phase: Phase,
    pub log: Vec<String>,
}

impl Game {
    pub fn lobby() -> Self {
        Self {
            players: Vec::new(),
            deck: Vec::new(),
            phase: Phase::Lobby,
            log: vec!["Waiting in lobby.".into()],
        }
    }

    pub fn add_player(&mut self, id: String, name: String) -> Result<(), SecurityError> {
        if !matches!(self.phase, Phase::Lobby) {
            return Err(SecurityError::WrongPhase);
        }
        if self.players.len() >= 6 {
            return Err(SecurityError::Rejected("room full".into()));
        }
        self.players.push(Player {
            id,
            name,
            coins: 0,
            hand: Vec::new(),
            revealed: Vec::new(),
        });
        Ok(())
    }

    pub fn start(&mut self) -> Result<(), SecurityError> {
        if !matches!(self.phase, Phase::Lobby) {
            return Err(SecurityError::WrongPhase);
        }
        if self.players.len() < 2 {
            return Err(SecurityError::Rejected("need two players".into()));
        }
        self.deck = fresh_deck();
        shuffle(&mut self.deck);
        let two_player = self.players.len() == 2;
        for (index, player) in self.players.iter_mut().enumerate() {
            player.coins = if two_player && index == 0 { 1 } else { 2 };
            player.hand = vec![self.deck.pop().unwrap(), self.deck.pop().unwrap()];
            player.revealed.clear();
        }
        let actor_id = self.players[0].id.clone();
        self.phase = Phase::AwaitingAction { actor_id };
        self.log.push("Game started.".into());
        Ok(())
    }

    pub fn apply(&mut self, player_id: &str, command: &GameCommand) -> Result<(), SecurityError> {
        match command {
            GameCommand::Action { action, target_id } => {
                self.apply_action(player_id, *action, target_id.clone())
            }
            GameCommand::Challenge => self.apply_challenge(player_id),
            GameCommand::Block { role } => self.apply_block(player_id, role.clone()),
            GameCommand::Pass => self.apply_pass(player_id),
            GameCommand::LoseInfluence { card_id } => self.apply_lose(player_id, card_id),
        }
    }

    fn apply_action(
        &mut self,
        player_id: &str,
        action: ActionKind,
        target_id: Option<String>,
    ) -> Result<(), SecurityError> {
        let actor_id = match &self.phase {
            Phase::AwaitingAction { actor_id } => actor_id.clone(),
            Phase::Lobby | Phase::GameOver { .. } => return Err(SecurityError::WrongPhase),
            _ => return Err(SecurityError::WrongPhase),
        };
        if actor_id != player_id {
            return Err(SecurityError::OutOfTurn);
        }
        let actor = self.player(player_id)?;
        if !actor.alive() {
            return Err(SecurityError::Rejected("eliminated".into()));
        }
        if actor.coins >= 10 && action != ActionKind::Coup {
            return Err(SecurityError::Rejected("must coup".into()));
        }
        if action.needs_target() {
            let target = target_id.as_deref().ok_or(SecurityError::Malformed)?;
            if target == player_id || self.player(target).is_err() || !self.player(target)?.alive()
            {
                return Err(SecurityError::Rejected("bad target".into()));
            }
        }
        match action {
            ActionKind::Income => {
                self.player_mut(player_id)?.coins += 1;
                self.log.push(format!("{player_id} income"));
                self.advance_turn(player_id);
            }
            ActionKind::Coup => {
                if self.player(player_id)?.coins < 7 {
                    return Err(SecurityError::Rejected("need 7 coins".into()));
                }
                self.player_mut(player_id)?.coins -= 7;
                let target = target_id.unwrap();
                self.log.push(format!("{player_id} coup {target}"));
                self.phase = Phase::AwaitingInfluence {
                    player_id: target,
                    resume_actor: player_id.to_string(),
                };
            }
            ActionKind::ForeignAid
            | ActionKind::Tax
            | ActionKind::Steal
            | ActionKind::Assassinate
            | ActionKind::Exchange => {
                if action == ActionKind::Assassinate {
                    if self.player(player_id)?.coins < 3 {
                        return Err(SecurityError::Rejected("need 3 coins".into()));
                    }
                    self.player_mut(player_id)?.coins -= 3;
                }
                let waiting = self
                    .players
                    .iter()
                    .filter(|p| p.alive() && p.id != player_id)
                    .map(|p| p.id.clone())
                    .collect();
                self.phase = Phase::AwaitingResponse {
                    actor_id: player_id.to_string(),
                    action,
                    target_id,
                    claim: action.claim(),
                    waiting,
                    block: None,
                };
            }
        }
        Ok(())
    }

    fn apply_challenge(&mut self, player_id: &str) -> Result<(), SecurityError> {
        let Phase::AwaitingResponse {
            actor_id,
            action,
            claim,
            waiting,
            block,
            target_id,
        } = self.phase.clone()
        else {
            return Err(SecurityError::WrongPhase);
        };
        if !waiting.iter().any(|id| id == player_id) {
            return Err(SecurityError::OutOfTurn);
        }
        if let Some(block) = block {
            let holds = self
                .player(&block.blocker_id)?
                .hand
                .iter()
                .any(|c| c.role == block.role);
            if holds {
                self.reveal_and_replace(&block.blocker_id, &block.role)?;
                self.phase = Phase::AwaitingInfluence {
                    player_id: player_id.to_string(),
                    resume_actor: actor_id,
                };
            } else {
                self.phase = Phase::AwaitingInfluence {
                    player_id: block.blocker_id,
                    resume_actor: actor_id.clone(),
                };
                self.resolve_action(&actor_id, action, target_id.as_deref())?;
            }
            return Ok(());
        }
        let Some(claim) = claim else {
            return Err(SecurityError::Rejected("cannot challenge".into()));
        };
        let holds = self.player(&actor_id)?.hand.iter().any(|c| c.role == claim);
        if holds {
            self.reveal_and_replace(&actor_id, &claim)?;
            self.phase = Phase::AwaitingInfluence {
                player_id: player_id.to_string(),
                resume_actor: actor_id.clone(),
            };
            self.resolve_action(&actor_id, action, target_id.as_deref())?;
        } else {
            if action == ActionKind::Assassinate {
                self.player_mut(&actor_id)?.coins += 3;
            }
            self.phase = Phase::AwaitingInfluence {
                player_id: actor_id.clone(),
                resume_actor: actor_id,
            };
        }
        Ok(())
    }

    fn apply_block(&mut self, player_id: &str, role: Role) -> Result<(), SecurityError> {
        let Phase::AwaitingResponse {
            actor_id,
            action,
            target_id,
            block,
            ..
        } = self.phase.clone()
        else {
            return Err(SecurityError::WrongPhase);
        };
        if block.is_some() {
            return Err(SecurityError::WrongPhase);
        }
        let allowed = match action {
            ActionKind::ForeignAid => role == Role::Duke,
            ActionKind::Steal => {
                target_id.as_deref() == Some(player_id)
                    && (role == Role::Captain || role == Role::Ambassador)
            }
            ActionKind::Assassinate => {
                target_id.as_deref() == Some(player_id) && role == Role::Contessa
            }
            _ => false,
        };
        if !allowed {
            return Err(SecurityError::Rejected("illegal block".into()));
        }
        if player_id == actor_id {
            return Err(SecurityError::OutOfTurn);
        }
        self.phase = Phase::AwaitingResponse {
            actor_id,
            action,
            target_id,
            claim: Some(role.clone()),
            waiting: self
                .players
                .iter()
                .filter(|p| p.alive() && p.id != player_id)
                .map(|p| p.id.clone())
                .collect(),
            block: Some(PendingBlock {
                blocker_id: player_id.to_string(),
                role,
            }),
        };
        Ok(())
    }

    fn apply_pass(&mut self, player_id: &str) -> Result<(), SecurityError> {
        let Phase::AwaitingResponse {
            actor_id,
            action,
            target_id,
            waiting,
            block,
            claim,
        } = self.phase.clone()
        else {
            return Err(SecurityError::WrongPhase);
        };
        if !waiting.iter().any(|id| id == player_id) {
            return Err(SecurityError::OutOfTurn);
        }
        let waiting: Vec<String> = waiting.into_iter().filter(|id| id != player_id).collect();
        if !waiting.is_empty() {
            self.phase = Phase::AwaitingResponse {
                actor_id,
                action,
                target_id,
                claim,
                waiting,
                block,
            };
            return Ok(());
        }
        if block.is_some() {
            self.log.push("block stood".into());
            self.advance_turn(&actor_id);
            return Ok(());
        }
        self.resolve_action(&actor_id, action, target_id.as_deref())?;
        if !matches!(
            self.phase,
            Phase::AwaitingInfluence { .. } | Phase::GameOver { .. }
        ) {
            self.advance_turn(&actor_id);
        }
        Ok(())
    }

    fn apply_lose(&mut self, player_id: &str, card_id: &str) -> Result<(), SecurityError> {
        let Phase::AwaitingInfluence {
            player_id: expected,
            resume_actor,
        } = self.phase.clone()
        else {
            return Err(SecurityError::WrongPhase);
        };
        if expected != player_id {
            return Err(SecurityError::OutOfTurn);
        }
        let player = self.player_mut(player_id)?;
        let index = player
            .hand
            .iter()
            .position(|card| card.id == card_id)
            .ok_or(SecurityError::Rejected("unknown card".into()))?;
        let card = player.hand.remove(index);
        player.revealed.push(card);
        if let Some(winner) = self.winner() {
            self.phase = Phase::GameOver { winner_id: winner };
        } else {
            self.advance_turn(&resume_actor);
        }
        Ok(())
    }

    fn resolve_action(
        &mut self,
        actor_id: &str,
        action: ActionKind,
        target_id: Option<&str>,
    ) -> Result<(), SecurityError> {
        match action {
            ActionKind::ForeignAid => {
                self.player_mut(actor_id)?.coins += 2;
            }
            ActionKind::Tax => {
                self.player_mut(actor_id)?.coins += 3;
            }
            ActionKind::Steal => {
                let target = target_id.ok_or(SecurityError::Malformed)?;
                let take = self.player(target)?.coins.min(2);
                self.player_mut(target)?.coins -= take;
                self.player_mut(actor_id)?.coins += take;
            }
            ActionKind::Assassinate => {
                let target = target_id.ok_or(SecurityError::Malformed)?.to_string();
                self.phase = Phase::AwaitingInfluence {
                    player_id: target,
                    resume_actor: actor_id.to_string(),
                };
            }
            ActionKind::Exchange => {
                let drawn = vec![
                    self.deck
                        .pop()
                        .ok_or(SecurityError::Rejected("empty deck".into()))?,
                    self.deck
                        .pop()
                        .ok_or(SecurityError::Rejected("empty deck".into()))?,
                ];
                let mut returned = Vec::new();
                {
                    let player = self.player_mut(actor_id)?;
                    player.hand.extend(drawn);
                    player.hand.sort_by(|a, b| a.id.cmp(&b.id));
                    while player.hand.len() > 2 {
                        returned.push(player.hand.pop().unwrap());
                    }
                }
                self.deck.extend(returned);
            }
            _ => {}
        }
        Ok(())
    }

    fn reveal_and_replace(&mut self, player_id: &str, role: &Role) -> Result<(), SecurityError> {
        let index = self
            .player(player_id)?
            .hand
            .iter()
            .position(|card| &card.role == role)
            .ok_or(SecurityError::Rejected("missing claim".into()))?;
        let mut card = self.player_mut(player_id)?.hand.remove(index);
        if let Some(drawn) = self.deck.pop() {
            self.player_mut(player_id)?.hand.push(drawn);
        }
        card.id = card_id();
        self.deck.push(card);
        shuffle(&mut self.deck);
        Ok(())
    }

    fn advance_turn(&mut self, actor_id: &str) {
        if let Some(winner) = self.winner() {
            self.phase = Phase::GameOver { winner_id: winner };
            return;
        }
        let ids: Vec<String> = self.players.iter().map(|p| p.id.clone()).collect();
        let start = ids.iter().position(|id| id == actor_id).unwrap_or(0);
        for offset in 1..=ids.len() {
            let next = &self.players[(start + offset) % ids.len()];
            if next.alive() {
                self.phase = Phase::AwaitingAction {
                    actor_id: next.id.clone(),
                };
                return;
            }
        }
    }

    fn winner(&self) -> Option<String> {
        let alive: Vec<_> = self.players.iter().filter(|p| p.alive()).collect();
        if alive.len() == 1 && !matches!(self.phase, Phase::Lobby) {
            Some(alive[0].id.clone())
        } else {
            None
        }
    }

    fn player(&self, id: &str) -> Result<&Player, SecurityError> {
        self.players
            .iter()
            .find(|p| p.id == id)
            .ok_or(SecurityError::Unauthorized)
    }

    fn player_mut(&mut self, id: &str) -> Result<&mut Player, SecurityError> {
        self.players
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or(SecurityError::Unauthorized)
    }

    pub fn hidden_card_ids_for(&self, viewer_id: &str) -> Vec<String> {
        let mut ids: Vec<String> = self.deck.iter().map(|c| c.id.clone()).collect();
        for player in &self.players {
            if player.id == viewer_id {
                continue;
            }
            ids.extend(player.hand.iter().map(|c| c.id.clone()));
        }
        ids
    }

    pub fn project(&self, room: &str, viewer_id: &str, host_id: &str) -> serde_json::Value {
        let you = self
            .players
            .iter()
            .find(|p| p.id == viewer_id)
            .map(|player| {
                serde_json::json!({
                    "id": player.id,
                    "cards": player.hand.iter().map(public_card).collect::<Vec<_>>(),
                    "coins": player.coins,
                })
            });
        let players: Vec<_> = self
            .players
            .iter()
            .map(|player| {
                serde_json::json!({
                    "id": player.id,
                    "name": player.name,
                    "coins": player.coins,
                    "influence": player.hand.len(),
                    "revealed": player.revealed.iter().map(public_card).collect::<Vec<_>>(),
                    "alive": player.alive(),
                    "host": player.id == host_id,
                })
            })
            .collect();
        serde_json::json!({
            "room": room,
            "phase": phase_name(&self.phase),
            "you": you,
            "players": players,
            "actorId": actor_id(&self.phase),
            "log": self.log,
            "started": !matches!(self.phase, Phase::Lobby),
        })
    }
}

fn public_card(card: &Card) -> PublicCard {
    PublicCard {
        id: card.id.clone(),
        role: card.role.clone(),
    }
}

fn phase_name(phase: &Phase) -> &'static str {
    match phase {
        Phase::Lobby => "lobby",
        Phase::AwaitingAction { .. } => "awaiting_action",
        Phase::AwaitingResponse { .. } => "awaiting_response",
        Phase::AwaitingInfluence { .. } => "awaiting_influence",
        Phase::GameOver { .. } => "game_over",
    }
}

fn actor_id(phase: &Phase) -> Option<String> {
    match phase {
        Phase::AwaitingAction { actor_id } => Some(actor_id.clone()),
        Phase::AwaitingResponse { actor_id, .. } => Some(actor_id.clone()),
        Phase::AwaitingInfluence { player_id, .. } => Some(player_id.clone()),
        _ => None,
    }
}

fn fresh_deck() -> Vec<Card> {
    let roles = [
        Role::Duke,
        Role::Assassin,
        Role::Captain,
        Role::Ambassador,
        Role::Contessa,
    ];
    let mut deck = Vec::new();
    for role in roles {
        for _ in 0..3 {
            deck.push(Card {
                id: card_id(),
                role: role.clone(),
            });
        }
    }
    deck
}

fn shuffle(deck: &mut [Card]) {
    use getrandom::getrandom;
    for i in (1..deck.len()).rev() {
        let mut buf = [0u8; 8];
        getrandom(&mut buf).expect("os csprng");
        let j = (u64::from_le_bytes(buf) as usize) % (i + 1);
        deck.swap(i, j);
    }
}
