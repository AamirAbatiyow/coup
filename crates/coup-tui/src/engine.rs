use serde::{Deserialize, Serialize};

pub const COPIES_PER_ROLE: usize = 3;
pub const CARD_COUNT: usize = 15;
pub const DEFAULT_BANK: u32 = 50;
pub const COUP_COST: u32 = 7;
pub const ASSASSINATE_COST: u32 = 3;
pub const MUST_COUP_COINS: u32 = 10;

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

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Card {
    pub id: String,
    pub role: Role,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Player {
    pub id: String,
    pub coins: u32,
    pub influences: Vec<Card>,
    pub revealed: Vec<Card>,
}

impl Player {
    pub fn alive(&self) -> bool {
        !self.influences.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Action {
    Income,
    ForeignAid,
    Coup { target: String },
    Tax,
    Assassinate { target: String },
    Steal { target: String },
    Exchange,
}

impl Action {
    pub fn claimed_role(&self) -> Option<Role> {
        match self {
            Action::Tax => Some(Role::Duke),
            Action::Assassinate { .. } => Some(Role::Assassin),
            Action::Steal { .. } => Some(Role::Captain),
            Action::Exchange => Some(Role::Ambassador),
            Action::Income | Action::ForeignAid | Action::Coup { .. } => None,
        }
    }

    pub fn target(&self) -> Option<&str> {
        match self {
            Action::Coup { target } | Action::Assassinate { target } | Action::Steal { target } => {
                Some(target)
            }
            _ => None,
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
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Command {
    Income,
    ForeignAid,
    Coup {
        target: String,
    },
    Tax,
    Assassinate {
        target: String,
    },
    Steal {
        target: String,
    },
    Exchange,
    Challenge,
    Pass,
    Block {
        role: Role,
    },
    Prove {
        #[serde(rename = "influenceIndex")]
        influence_index: usize,
    },
    Concede,
    Reveal {
        #[serde(rename = "influenceIndex")]
        influence_index: usize,
    },
    ReturnCards {
        #[serde(rename = "cardIds")]
        card_ids: [String; 2],
    },
}

impl Command {
    pub fn as_action(&self) -> Option<Action> {
        match self {
            Command::Income => Some(Action::Income),
            Command::ForeignAid => Some(Action::ForeignAid),
            Command::Coup { target } => Some(Action::Coup {
                target: target.clone(),
            }),
            Command::Tax => Some(Action::Tax),
            Command::Assassinate { target } => Some(Action::Assassinate {
                target: target.clone(),
            }),
            Command::Steal { target } => Some(Action::Steal {
                target: target.clone(),
            }),
            Command::Exchange => Some(Action::Exchange),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChallengeSource {
    Action,
    Block,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Continuation {
    EndTurn,
    OpenBlockOrResolve { action: Action, actor: String },
    ResolveAction { action: Action, actor: String },
    CancelAction { action: Action, actor: String },
    BlockSucceeded,
    AfterFailedBlockChallenge { action: Action, actor: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    AwaitAction {
        actor: String,
    },
    AwaitActionChallenge {
        actor: String,
        action: Action,
        claimed_role: Role,
        pending: Vec<String>,
    },
    AwaitProve {
        claimant: String,
        challenger: String,
        claimed_role: Role,
        source: ChallengeSource,
        action: Action,
        actor: String,
    },
    AwaitBlock {
        actor: String,
        action: Action,
        pending: Vec<String>,
    },
    AwaitBlockChallenge {
        actor: String,
        action: Action,
        blocker: String,
        claimed_role: Role,
        pending: Vec<String>,
    },
    AwaitLoseInfluence {
        actor: String,
        player: String,
        then: Continuation,
    },
    AwaitExchange {
        actor: String,
        drawn: Vec<Card>,
    },
    GameOver {
        winner: String,
    },
}

impl Phase {
    pub fn kind(&self) -> &'static str {
        match self {
            Phase::AwaitAction { .. } => "awaitAction",
            Phase::AwaitActionChallenge { .. } => "awaitActionChallenge",
            Phase::AwaitProve { .. } => "awaitProve",
            Phase::AwaitBlock { .. } => "awaitBlock",
            Phase::AwaitBlockChallenge { .. } => "awaitBlockChallenge",
            Phase::AwaitLoseInfluence { .. } => "awaitLoseInfluence",
            Phase::AwaitExchange { .. } => "awaitExchange",
            Phase::GameOver { .. } => "gameOver",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Game {
    pub players: Vec<Player>,
    pub deck: Vec<Card>,
    pub treasury: u32,
    pub bank: u32,
    pub phase: Phase,
    pub actor: String,
    pub turn: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EngineError {
    pub code: &'static str,
    pub message: String,
}

impl EngineError {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

pub trait GameRng {
    fn next_u32(&mut self) -> u32;
}

pub struct SeedRng {
    state: u64,
}

impl SeedRng {
    pub fn new(seed: u64) -> Self {
        Self { state: seed | 1 }
    }
}

impl GameRng for SeedRng {
    fn next_u32(&mut self) -> u32 {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 7;
        self.state ^= self.state << 17;
        self.state as u32
    }
}

impl GameRng for rand::rngs::StdRng {
    fn next_u32(&mut self) -> u32 {
        rand::Rng::gen(self)
    }
}

fn shuffle<T>(items: &mut [T], rng: &mut impl GameRng) {
    for i in (1..items.len()).rev() {
        let j = (rng.next_u32() as usize) % (i + 1);
        items.swap(i, j);
    }
}

pub fn standard_deck() -> Vec<Card> {
    let mut cards = Vec::with_capacity(CARD_COUNT);
    let mut n = 0usize;
    for role in Role::ALL {
        for _ in 0..COPIES_PER_ROLE {
            cards.push(Card {
                id: format!("c{n}"),
                role,
            });
            n += 1;
        }
    }
    cards
}

pub fn create_game(player_ids: &[String], rng: &mut impl GameRng) -> Result<Game, EngineError> {
    if player_ids.len() < 2 || player_ids.len() > 6 {
        return Err(EngineError::new(
            "invalidSetup",
            "Coup requires 2 to 6 players",
        ));
    }
    let mut seen = std::collections::HashSet::new();
    for id in player_ids {
        if id.is_empty() || !seen.insert(id) {
            return Err(EngineError::new(
                "invalidSetup",
                "player ids must be unique",
            ));
        }
    }
    let mut deck = standard_deck();
    shuffle(&mut deck, rng);
    let start = player_ids[0].clone();
    let mut players = Vec::new();
    let mut paid = 0u32;
    for (index, id) in player_ids.iter().enumerate() {
        let influences = deck.drain(0..2).collect::<Vec<_>>();
        let coins = if player_ids.len() == 2 && index == 0 {
            1
        } else {
            2
        };
        paid += coins;
        players.push(Player {
            id: id.clone(),
            coins,
            influences,
            revealed: Vec::new(),
        });
    }
    Ok(Game {
        players,
        deck,
        treasury: DEFAULT_BANK - paid,
        bank: DEFAULT_BANK,
        phase: Phase::AwaitAction {
            actor: start.clone(),
        },
        actor: start,
        turn: 1,
    })
}

fn living_ids(game: &Game) -> Vec<String> {
    game.players
        .iter()
        .filter(|player| player.alive())
        .map(|player| player.id.clone())
        .collect()
}

fn other_living(game: &Game, actor: &str) -> Vec<String> {
    living_ids(game)
        .into_iter()
        .filter(|id| id != actor)
        .collect()
}

fn living_winner(game: &Game) -> Option<String> {
    let living = living_ids(game);
    if living.len() == 1 {
        living.into_iter().next()
    } else {
        None
    }
}

fn next_living_actor(game: &Game, actor: &str) -> String {
    let ids: Vec<&str> = game
        .players
        .iter()
        .map(|player| player.id.as_str())
        .collect();
    let start = ids.iter().position(|id| *id == actor).unwrap_or(0);
    for offset in 1..=ids.len() {
        let id = ids[(start + offset) % ids.len()];
        if game
            .players
            .iter()
            .any(|player| player.id == id && player.alive())
        {
            return id.to_string();
        }
    }
    actor.to_string()
}

fn take_treasury(game: &mut Game, amount: u32) -> u32 {
    let taken = amount.min(game.treasury);
    game.treasury -= taken;
    taken
}

fn add_coins(game: &mut Game, player_id: &str, amount: u32) {
    if let Some(player) = game
        .players
        .iter_mut()
        .find(|player| player.id == player_id)
    {
        player.coins += amount;
    }
}

fn pay_to_treasury(game: &mut Game, player_id: &str, amount: u32) -> Result<(), EngineError> {
    let player = game
        .players
        .iter_mut()
        .find(|player| player.id == player_id)
        .ok_or_else(|| EngineError::new("unknownPlayer", "player is not in this game"))?;
    if player.coins < amount {
        return Err(EngineError::new("insufficientCoins", "not enough coins"));
    }
    player.coins -= amount;
    game.treasury += amount;
    Ok(())
}

fn eliminate_if_dead(game: &mut Game, player_id: &str) {
    if let Some(player) = game
        .players
        .iter_mut()
        .find(|player| player.id == player_id)
    {
        if player.influences.is_empty() && player.coins > 0 {
            game.treasury += player.coins;
            player.coins = 0;
        }
    }
}

fn reveal_influence(game: &mut Game, player_id: &str, index: usize) -> Result<(), EngineError> {
    let player = game
        .players
        .iter_mut()
        .find(|player| player.id == player_id)
        .ok_or_else(|| EngineError::new("unknownPlayer", "player is not in this game"))?;
    if index >= player.influences.len() {
        return Err(EngineError::new(
            "invalidInfluenceIndex",
            "influence index is out of range",
        ));
    }
    let card = player.influences.remove(index);
    player.revealed.push(card);
    eliminate_if_dead(game, player_id);
    Ok(())
}

fn end_turn(game: &mut Game) {
    if let Some(winner) = living_winner(game) {
        game.phase = Phase::GameOver { winner };
        return;
    }
    let actor = next_living_actor(game, &game.actor);
    game.actor = actor.clone();
    game.turn += 1;
    game.phase = Phase::AwaitAction { actor };
}

fn lose_influence(game: &mut Game, player_id: &str, then: Continuation) {
    if let Some(winner) = living_winner(game) {
        game.phase = Phase::GameOver { winner };
        return;
    }
    let Some(player) = game.players.iter().find(|player| player.id == player_id) else {
        run_continuation(game, then);
        return;
    };
    if player.influences.is_empty() {
        run_continuation(game, then);
        return;
    }
    if player.influences.len() == 1 {
        let _ = reveal_influence(game, player_id, 0);
        if let Some(winner) = living_winner(game) {
            game.phase = Phase::GameOver { winner };
            return;
        }
        run_continuation(game, then);
        return;
    }
    game.phase = Phase::AwaitLoseInfluence {
        actor: game.actor.clone(),
        player: player_id.to_string(),
        then,
    };
}

fn eligible_blockers(game: &Game, actor: &str, action: &Action) -> Vec<String> {
    match action {
        Action::ForeignAid => other_living(game, actor),
        Action::Steal { target } | Action::Assassinate { target } => {
            if game
                .players
                .iter()
                .any(|player| player.id == *target && player.alive())
            {
                vec![target.clone()]
            } else {
                Vec::new()
            }
        }
        _ => Vec::new(),
    }
}

fn legal_block_roles(action: &Action) -> &'static [Role] {
    match action {
        Action::ForeignAid => &[Role::Duke],
        Action::Steal { .. } => &[Role::Captain, Role::Ambassador],
        Action::Assassinate { .. } => &[Role::Contessa],
        _ => &[],
    }
}

fn resolve_action(game: &mut Game, actor: &str, action: &Action) {
    if let Some(winner) = living_winner(game) {
        game.phase = Phase::GameOver { winner };
        return;
    }
    match action {
        Action::Income => {
            let taken = take_treasury(game, 1);
            add_coins(game, actor, taken);
            end_turn(game);
        }
        Action::ForeignAid => {
            let taken = take_treasury(game, 2);
            add_coins(game, actor, taken);
            end_turn(game);
        }
        Action::Tax => {
            let taken = take_treasury(game, 3);
            add_coins(game, actor, taken);
            end_turn(game);
        }
        Action::Coup { target } | Action::Assassinate { target } => {
            let alive = game
                .players
                .iter()
                .any(|player| player.id == *target && player.alive());
            if !alive {
                end_turn(game);
                return;
            }
            lose_influence(game, target, Continuation::EndTurn);
        }
        Action::Steal { target } => {
            let amount = game
                .players
                .iter()
                .find(|player| player.id == *target)
                .map(|player| player.coins.min(2))
                .unwrap_or(0);
            if let Some(target_player) = game.players.iter_mut().find(|player| player.id == *target)
            {
                target_player.coins -= amount;
            }
            add_coins(game, actor, amount);
            end_turn(game);
        }
        Action::Exchange => {
            if game.deck.len() < 2 {
                end_turn(game);
                return;
            }
            let drawn = game.deck.drain(0..2).collect();
            game.phase = Phase::AwaitExchange {
                actor: actor.to_string(),
                drawn,
            };
        }
    }
}

fn open_block_or_resolve(game: &mut Game, actor: &str, action: &Action) {
    if let Some(winner) = living_winner(game) {
        game.phase = Phase::GameOver { winner };
        return;
    }
    if !action.blockable() {
        resolve_action(game, actor, action);
        return;
    }
    let pending = eligible_blockers(game, actor, action);
    if pending.is_empty() {
        resolve_action(game, actor, action);
        return;
    }
    game.phase = Phase::AwaitBlock {
        actor: actor.to_string(),
        action: action.clone(),
        pending,
    };
}

fn open_challenge_or_continue(game: &mut Game, actor: &str, action: &Action) {
    let Some(claimed_role) = action.claimed_role() else {
        open_block_or_resolve(game, actor, action);
        return;
    };
    let pending = other_living(game, actor);
    if pending.is_empty() {
        open_block_or_resolve(game, actor, action);
        return;
    }
    game.phase = Phase::AwaitActionChallenge {
        actor: actor.to_string(),
        action: action.clone(),
        claimed_role,
        pending,
    };
}

fn refund_assassinate(game: &mut Game, actor: &str, action: &Action) {
    if matches!(action, Action::Assassinate { .. }) {
        add_coins(game, actor, ASSASSINATE_COST);
        game.treasury = game.treasury.saturating_sub(ASSASSINATE_COST);
    }
}

fn cancel_action(game: &mut Game, actor: &str, action: &Action) {
    refund_assassinate(game, actor, action);
    end_turn(game);
}

fn run_continuation(game: &mut Game, then: Continuation) {
    if let Some(winner) = living_winner(game) {
        game.phase = Phase::GameOver { winner };
        return;
    }
    match then {
        Continuation::EndTurn => end_turn(game),
        Continuation::OpenBlockOrResolve { action, actor } => {
            open_block_or_resolve(game, &actor, &action)
        }
        Continuation::ResolveAction { action, actor } => resolve_action(game, &actor, &action),
        Continuation::CancelAction { action, actor } => cancel_action(game, &actor, &action),
        Continuation::BlockSucceeded => end_turn(game),
        Continuation::AfterFailedBlockChallenge { action, actor } => {
            resolve_action(game, &actor, &action)
        }
    }
}

fn require_living(game: &Game, player_id: &str) -> Result<(), EngineError> {
    let player = game
        .players
        .iter()
        .find(|player| player.id == player_id)
        .ok_or_else(|| EngineError::new("unknownPlayer", "player is not in this game"))?;
    if !player.alive() {
        return Err(EngineError::new(
            "eliminated",
            "eliminated players cannot act",
        ));
    }
    Ok(())
}

fn target_error(game: &Game, actor: &str, target: &str) -> Result<(), EngineError> {
    if target == actor {
        return Err(EngineError::new(
            "cannotTargetSelf",
            "cannot target yourself",
        ));
    }
    let player = game
        .players
        .iter()
        .find(|player| player.id == target)
        .ok_or_else(|| EngineError::new("invalidTarget", "target is not in this game"))?;
    if !player.alive() {
        return Err(EngineError::new(
            "invalidTarget",
            "cannot target an eliminated player",
        ));
    }
    Ok(())
}

fn apply_action(game: &mut Game, player_id: &str, action: Action) -> Result<(), EngineError> {
    match &game.phase {
        Phase::AwaitAction { actor } if actor == player_id => {}
        Phase::AwaitAction { .. } => {
            return Err(EngineError::new(
                "notActor",
                "only the current player may act",
            ));
        }
        _ => {
            return Err(EngineError::new(
                "wrongPhase",
                "an action can only start on your turn",
            ));
        }
    }
    let coins = game
        .players
        .iter()
        .find(|player| player.id == player_id)
        .map(|player| player.coins)
        .unwrap_or(0);
    if coins >= MUST_COUP_COINS && !matches!(action, Action::Coup { .. }) {
        return Err(EngineError::new(
            "mustCoup",
            "a player with 10 or more coins must Coup",
        ));
    }
    if let Some(target) = action.target() {
        target_error(game, player_id, target)?;
    }
    if matches!(action, Action::Coup { .. }) && coins < COUP_COST {
        return Err(EngineError::new("insufficientCoins", "Coup costs 7 coins"));
    }
    if matches!(action, Action::Assassinate { .. }) && coins < ASSASSINATE_COST {
        return Err(EngineError::new(
            "insufficientCoins",
            "Assassinate costs 3 coins",
        ));
    }
    match &action {
        Action::Coup { .. } => {
            pay_to_treasury(game, player_id, COUP_COST)?;
            resolve_action(game, player_id, &action);
        }
        Action::Assassinate { .. } => {
            pay_to_treasury(game, player_id, ASSASSINATE_COST)?;
            open_challenge_or_continue(game, player_id, &action);
        }
        Action::Income => resolve_action(game, player_id, &action),
        Action::ForeignAid => open_block_or_resolve(game, player_id, &action),
        Action::Tax | Action::Steal { .. } | Action::Exchange => {
            open_challenge_or_continue(game, player_id, &action);
        }
    }
    Ok(())
}

fn apply_pass(game: &mut Game, player_id: &str) -> Result<(), EngineError> {
    match game.phase.clone() {
        Phase::AwaitActionChallenge {
            actor,
            action,
            pending,
            ..
        } => {
            if actor == player_id {
                return Err(EngineError::new(
                    "cannotChallengeSelf",
                    "the actor cannot pass their own claim window",
                ));
            }
            if !pending.iter().any(|id| id == player_id) {
                return Err(EngineError::new(
                    "alreadyResponded",
                    "player has already responded or cannot respond",
                ));
            }
            let pending: Vec<String> = pending.into_iter().filter(|id| id != player_id).collect();
            if pending.is_empty() {
                open_block_or_resolve(game, &actor, &action);
            } else if let Phase::AwaitActionChallenge { pending: slot, .. } = &mut game.phase {
                *slot = pending;
            }
            Ok(())
        }
        Phase::AwaitBlock {
            actor,
            action,
            pending,
        } => {
            if !pending.iter().any(|id| id == player_id) {
                return Err(EngineError::new(
                    "alreadyResponded",
                    "player has already responded or cannot block",
                ));
            }
            let pending: Vec<String> = pending.into_iter().filter(|id| id != player_id).collect();
            if pending.is_empty() {
                resolve_action(game, &actor, &action);
            } else if let Phase::AwaitBlock { pending: slot, .. } = &mut game.phase {
                *slot = pending;
            }
            Ok(())
        }
        Phase::AwaitBlockChallenge {
            blocker, pending, ..
        } => {
            if blocker == player_id {
                return Err(EngineError::new(
                    "cannotChallengeSelf",
                    "the blocker cannot pass their own claim window",
                ));
            }
            if !pending.iter().any(|id| id == player_id) {
                return Err(EngineError::new(
                    "alreadyResponded",
                    "player has already responded or cannot respond",
                ));
            }
            let pending: Vec<String> = pending.into_iter().filter(|id| id != player_id).collect();
            if pending.is_empty() {
                end_turn(game);
            } else if let Phase::AwaitBlockChallenge { pending: slot, .. } = &mut game.phase {
                *slot = pending;
            }
            Ok(())
        }
        _ => Err(EngineError::new(
            "wrongPhase",
            "pass is only legal in a challenge or block window",
        )),
    }
}

fn apply_challenge(game: &mut Game, player_id: &str) -> Result<(), EngineError> {
    match game.phase.clone() {
        Phase::AwaitActionChallenge {
            actor,
            action,
            claimed_role,
            pending,
        } => {
            if actor == player_id {
                return Err(EngineError::new(
                    "cannotChallengeSelf",
                    "the actor cannot challenge their own claim",
                ));
            }
            if !pending.iter().any(|id| id == player_id) {
                return Err(EngineError::new(
                    "alreadyResponded",
                    "challenge window is closed for this player",
                ));
            }
            game.phase = Phase::AwaitProve {
                claimant: actor.clone(),
                challenger: player_id.to_string(),
                claimed_role,
                source: ChallengeSource::Action,
                action,
                actor,
            };
            Ok(())
        }
        Phase::AwaitBlockChallenge {
            actor,
            action,
            blocker,
            claimed_role,
            pending,
        } => {
            if blocker == player_id {
                return Err(EngineError::new(
                    "cannotChallengeSelf",
                    "the blocker cannot challenge their own claim",
                ));
            }
            if !pending.iter().any(|id| id == player_id) {
                return Err(EngineError::new(
                    "alreadyResponded",
                    "challenge window is closed for this player",
                ));
            }
            game.phase = Phase::AwaitProve {
                claimant: blocker,
                challenger: player_id.to_string(),
                claimed_role,
                source: ChallengeSource::Block,
                action,
                actor,
            };
            Ok(())
        }
        _ => Err(EngineError::new(
            "wrongPhase",
            "challenge is only legal in a challenge window",
        )),
    }
}

fn apply_block(game: &mut Game, player_id: &str, role: Role) -> Result<(), EngineError> {
    let Phase::AwaitBlock {
        actor,
        action,
        pending,
    } = game.phase.clone()
    else {
        return Err(EngineError::new(
            "wrongPhase",
            "block is only legal in a block window",
        ));
    };
    if !pending.iter().any(|id| id == player_id) {
        return Err(EngineError::new(
            "notEligibleToBlock",
            "player cannot block this action",
        ));
    }
    if !legal_block_roles(&action).contains(&role) {
        return Err(EngineError::new(
            "invalidBlockRole",
            "that role cannot block this action",
        ));
    }
    let pending = other_living(game, player_id);
    if pending.is_empty() {
        end_turn(game);
        return Ok(());
    }
    game.phase = Phase::AwaitBlockChallenge {
        actor,
        action,
        blocker: player_id.to_string(),
        claimed_role: role,
        pending,
    };
    Ok(())
}

fn prove_claim(
    game: &mut Game,
    claimant: &str,
    influence_index: usize,
    rng: &mut impl GameRng,
) -> Result<(), EngineError> {
    let player = game
        .players
        .iter_mut()
        .find(|player| player.id == claimant)
        .ok_or_else(|| EngineError::new("unknownPlayer", "player is not in this game"))?;
    if influence_index >= player.influences.len() {
        return Err(EngineError::new(
            "invalidInfluenceIndex",
            "influence index is out of range",
        ));
    }
    let card = player.influences.remove(influence_index);
    game.deck.push(card);
    shuffle(&mut game.deck, rng);
    if game.deck.is_empty() {
        return Err(EngineError::new("invalidSetup", "court deck is empty"));
    }
    let drawn = game.deck.remove(0);
    if let Some(player) = game.players.iter_mut().find(|player| player.id == claimant) {
        player.influences.push(drawn);
    }
    Ok(())
}

fn apply_prove(
    game: &mut Game,
    player_id: &str,
    influence_index: usize,
    rng: &mut impl GameRng,
) -> Result<(), EngineError> {
    let Phase::AwaitProve {
        claimant,
        challenger,
        claimed_role,
        source,
        action,
        actor,
    } = game.phase.clone()
    else {
        return Err(EngineError::new(
            "wrongPhase",
            "prove is only legal after a challenge",
        ));
    };
    if claimant != player_id {
        return Err(EngineError::new(
            "notActor",
            "only the challenged player may prove",
        ));
    }
    let role = game
        .players
        .iter()
        .find(|player| player.id == player_id)
        .and_then(|player| player.influences.get(influence_index))
        .map(|card| card.role)
        .ok_or_else(|| {
            EngineError::new("invalidInfluenceIndex", "influence index is out of range")
        })?;
    if role != claimed_role {
        return Err(EngineError::new(
            "cannotProve",
            "that card does not match the claimed role",
        ));
    }
    prove_claim(game, player_id, influence_index, rng)?;
    let then = match source {
        ChallengeSource::Action => Continuation::OpenBlockOrResolve { action, actor },
        ChallengeSource::Block => Continuation::BlockSucceeded,
    };
    lose_influence(game, &challenger, then);
    Ok(())
}

fn apply_concede(game: &mut Game, player_id: &str) -> Result<(), EngineError> {
    let Phase::AwaitProve {
        claimant,
        source,
        action,
        actor,
        ..
    } = game.phase.clone()
    else {
        return Err(EngineError::new(
            "wrongPhase",
            "concede is only legal after a challenge",
        ));
    };
    if claimant != player_id {
        return Err(EngineError::new(
            "notActor",
            "only the challenged player may concede",
        ));
    }
    match source {
        ChallengeSource::Action => {
            refund_assassinate(game, &actor, &action);
            lose_influence(game, &claimant, Continuation::EndTurn);
        }
        ChallengeSource::Block => {
            lose_influence(
                game,
                &claimant,
                Continuation::AfterFailedBlockChallenge { action, actor },
            );
        }
    }
    Ok(())
}

fn apply_reveal(
    game: &mut Game,
    player_id: &str,
    influence_index: usize,
) -> Result<(), EngineError> {
    let Phase::AwaitLoseInfluence { player, then, .. } = game.phase.clone() else {
        return Err(EngineError::new(
            "wrongPhase",
            "reveal is only legal when losing influence",
        ));
    };
    if player != player_id {
        return Err(EngineError::new(
            "notActor",
            "only the losing player may reveal",
        ));
    }
    reveal_influence(game, player_id, influence_index)?;
    run_continuation(game, then);
    Ok(())
}

fn apply_return_cards(
    game: &mut Game,
    player_id: &str,
    card_ids: &[String; 2],
    rng: &mut impl GameRng,
) -> Result<(), EngineError> {
    let Phase::AwaitExchange { actor, drawn } = game.phase.clone() else {
        return Err(EngineError::new(
            "wrongPhase",
            "returnCards is only legal during Exchange",
        ));
    };
    if actor != player_id {
        return Err(EngineError::new(
            "notActor",
            "only the exchanging player may return cards",
        ));
    }
    if card_ids[0] == card_ids[1] {
        return Err(EngineError::new(
            "invalidReturnCards",
            "must return two distinct cards",
        ));
    }
    let player = game
        .players
        .iter()
        .find(|player| player.id == player_id)
        .ok_or_else(|| EngineError::new("unknownPlayer", "player is not in this game"))?;
    let mut pool = player.influences.clone();
    pool.extend(drawn);
    if !pool.iter().any(|card| card.id == card_ids[0])
        || !pool.iter().any(|card| card.id == card_ids[1])
    {
        return Err(EngineError::new(
            "invalidReturnCards",
            "returned cards must come from the exchange pool",
        ));
    }
    let keep: Vec<Card> = pool
        .into_iter()
        .filter(|card| card.id != card_ids[0] && card.id != card_ids[1])
        .collect();
    if keep.len() != player.influences.len() {
        return Err(EngineError::new(
            "invalidReturnCards",
            "exchange must keep the same influence count",
        ));
    }
    let returned: Vec<Card> = {
        let mut cards = Vec::new();
        for id in card_ids {
            if let Some(card) = player
                .influences
                .iter()
                .chain(match &game.phase {
                    Phase::AwaitExchange { drawn, .. } => drawn.iter(),
                    _ => [].iter(),
                })
                .find(|card| card.id == *id)
            {
                cards.push(card.clone());
            }
        }
        cards
    };
    game.deck.extend(returned);
    shuffle(&mut game.deck, rng);
    if let Some(player) = game
        .players
        .iter_mut()
        .find(|player| player.id == player_id)
    {
        player.influences = keep;
    }
    end_turn(game);
    Ok(())
}

pub fn apply(
    game: &Game,
    player_id: &str,
    command: &Command,
    rng: &mut impl GameRng,
) -> Result<Game, EngineError> {
    let mut next = game.clone();
    if matches!(next.phase, Phase::GameOver { .. }) {
        return Err(EngineError::new("gameOver", "the game is over"));
    }
    require_living(&next, player_id)?;
    match command {
        Command::Income
        | Command::ForeignAid
        | Command::Tax
        | Command::Exchange
        | Command::Coup { .. }
        | Command::Assassinate { .. }
        | Command::Steal { .. } => {
            apply_action(&mut next, player_id, command.as_action().unwrap())?;
        }
        Command::Pass => apply_pass(&mut next, player_id)?,
        Command::Challenge => apply_challenge(&mut next, player_id)?,
        Command::Block { role } => apply_block(&mut next, player_id, *role)?,
        Command::Prove { influence_index } => {
            apply_prove(&mut next, player_id, *influence_index, rng)?
        }
        Command::Concede => apply_concede(&mut next, player_id)?,
        Command::Reveal { influence_index } => {
            apply_reveal(&mut next, player_id, *influence_index)?
        }
        Command::ReturnCards { card_ids } => {
            apply_return_cards(&mut next, player_id, card_ids, rng)?
        }
    }
    Ok(next)
}

fn action_commands(game: &Game, actor_id: &str) -> Vec<Command> {
    let Some(actor) = game.players.iter().find(|player| player.id == actor_id) else {
        return Vec::new();
    };
    if !actor.alive() {
        return Vec::new();
    }
    let opponents = other_living(game, actor_id);
    let mut coups = Vec::new();
    if actor.coins >= COUP_COST {
        for target in &opponents {
            coups.push(Command::Coup {
                target: target.clone(),
            });
        }
    }
    if actor.coins >= MUST_COUP_COINS {
        return coups;
    }
    let mut commands = vec![
        Command::Income,
        Command::ForeignAid,
        Command::Tax,
        Command::Exchange,
    ];
    commands.extend(coups);
    if actor.coins >= ASSASSINATE_COST {
        for target in &opponents {
            commands.push(Command::Assassinate {
                target: target.clone(),
            });
        }
    }
    for target in opponents {
        commands.push(Command::Steal { target });
    }
    commands
}

fn pair_returns(cards: &[Card]) -> Vec<Command> {
    let mut commands = Vec::new();
    for i in 0..cards.len() {
        for j in (i + 1)..cards.len() {
            commands.push(Command::ReturnCards {
                card_ids: [cards[i].id.clone(), cards[j].id.clone()],
            });
        }
    }
    commands
}

pub fn legal_commands(game: &Game, player_id: &str) -> Vec<Command> {
    match &game.phase {
        Phase::GameOver { .. } => Vec::new(),
        Phase::AwaitAction { actor } if actor == player_id => action_commands(game, actor),
        Phase::AwaitAction { .. } => Vec::new(),
        Phase::AwaitActionChallenge { pending, .. }
        | Phase::AwaitBlockChallenge { pending, .. } => {
            if pending.iter().any(|id| id == player_id) {
                vec![Command::Challenge, Command::Pass]
            } else {
                Vec::new()
            }
        }
        Phase::AwaitBlock {
            action, pending, ..
        } => {
            if !pending.iter().any(|id| id == player_id) {
                return Vec::new();
            }
            let mut commands = vec![Command::Pass];
            for role in legal_block_roles(action) {
                commands.push(Command::Block { role: *role });
            }
            commands
        }
        Phase::AwaitProve {
            claimant,
            claimed_role,
            ..
        } if claimant == player_id => {
            let mut commands = vec![Command::Concede];
            if let Some(player) = game.players.iter().find(|player| player.id == player_id) {
                for (index, card) in player.influences.iter().enumerate() {
                    if card.role == *claimed_role {
                        commands.push(Command::Prove {
                            influence_index: index,
                        });
                    }
                }
            }
            commands
        }
        Phase::AwaitProve { .. } => Vec::new(),
        Phase::AwaitLoseInfluence { player, .. } if player == player_id => game
            .players
            .iter()
            .find(|entry| entry.id == player_id)
            .map(|entry| {
                (0..entry.influences.len())
                    .map(|influence_index| Command::Reveal { influence_index })
                    .collect()
            })
            .unwrap_or_default(),
        Phase::AwaitLoseInfluence { .. } => Vec::new(),
        Phase::AwaitExchange { actor, drawn } if actor == player_id => {
            let mut pool = game
                .players
                .iter()
                .find(|player| player.id == player_id)
                .map(|player| player.influences.clone())
                .unwrap_or_default();
            pool.extend(drawn.clone());
            pair_returns(&pool)
        }
        Phase::AwaitExchange { .. } => Vec::new(),
    }
}

pub fn waiting_on(game: &Game) -> Vec<String> {
    match &game.phase {
        Phase::AwaitAction { actor } => vec![actor.clone()],
        Phase::AwaitActionChallenge { pending, .. }
        | Phase::AwaitBlock { pending, .. }
        | Phase::AwaitBlockChallenge { pending, .. } => pending.clone(),
        Phase::AwaitProve { claimant, .. } => vec![claimant.clone()],
        Phase::AwaitLoseInfluence { player, .. } => vec![player.clone()],
        Phase::AwaitExchange { actor, .. } => vec![actor.clone()],
        Phase::GameOver { .. } => Vec::new(),
    }
}

pub fn check_invariants(game: &Game) -> Result<(), EngineError> {
    let mut cards = game.deck.clone();
    let mut coins = game.treasury;
    for player in &game.players {
        cards.extend(player.influences.clone());
        cards.extend(player.revealed.clone());
        coins += player.coins;
        if player.coins > game.bank {
            return Err(EngineError::new("invariant", "player coins exceed bank"));
        }
    }
    if let Phase::AwaitExchange { drawn, .. } = &game.phase {
        cards.extend(drawn.clone());
    }
    if cards.len() != CARD_COUNT {
        return Err(EngineError::new(
            "invariant",
            format!("expected 15 cards, found {}", cards.len()),
        ));
    }
    for role in Role::ALL {
        let count = cards.iter().filter(|card| card.role == role).count();
        if count != COPIES_PER_ROLE {
            return Err(EngineError::new(
                "invariant",
                format!("{} count is {count}", role.name()),
            ));
        }
    }
    if coins != game.bank {
        return Err(EngineError::new(
            "invariant",
            format!("coin total {coins} != bank {}", game.bank),
        ));
    }
    if !matches!(game.phase, Phase::GameOver { .. }) && waiting_on(game).is_empty() {
        return Err(EngineError::new(
            "invariant",
            "non-terminal state has no actor",
        ));
    }
    Ok(())
}

pub fn phase_label(game: &Game, names: &dyn Fn(&str) -> String) -> String {
    match &game.phase {
        Phase::AwaitAction { actor } => format!("{} to act", names(actor)),
        Phase::AwaitActionChallenge {
            actor,
            claimed_role,
            ..
        } => format!(
            "{} claims {}. Challenge or pass.",
            names(actor),
            claimed_role.name()
        ),
        Phase::AwaitProve {
            claimant,
            claimed_role,
            ..
        } => format!(
            "{} must prove {} or concede",
            names(claimant),
            claimed_role.name()
        ),
        Phase::AwaitBlock { actor, action, .. } => {
            format!(
                "{} waits for a block on {}",
                names(actor),
                action_name(action)
            )
        }
        Phase::AwaitBlockChallenge {
            blocker,
            claimed_role,
            ..
        } => format!(
            "{} claims {} to block. Challenge or pass.",
            names(blocker),
            claimed_role.name()
        ),
        Phase::AwaitLoseInfluence { player, .. } => {
            format!("{} must reveal an influence", names(player))
        }
        Phase::AwaitExchange { actor, .. } => format!("{} is exchanging cards", names(actor)),
        Phase::GameOver { winner } => format!("{} wins", names(winner)),
    }
}

pub fn action_name(action: &Action) -> &'static str {
    match action {
        Action::Income => "Income",
        Action::ForeignAid => "Foreign Aid",
        Action::Coup { .. } => "Coup",
        Action::Tax => "Tax",
        Action::Assassinate { .. } => "Assassinate",
        Action::Steal { .. } => "Steal",
        Action::Exchange => "Exchange",
    }
}
