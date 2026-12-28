use serde::{Deserialize, Serialize};

use crate::rng::Rng;

pub const BANK: u16 = 50;
pub const ROLE_COPIES: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Card {
    pub role: Role,
    pub revealed: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Player {
    pub coins: u16,
    pub cards: Vec<Card>,
}

impl Player {
    pub fn alive(&self) -> bool {
        self.cards.iter().any(|c| !c.revealed)
    }

    pub fn influence(&self) -> u8 {
        self.cards.iter().filter(|c| !c.revealed).count() as u8
    }

    pub fn unrevealed_indices(&self) -> Vec<usize> {
        self.cards
            .iter()
            .enumerate()
            .filter(|(_, c)| !c.revealed)
            .map(|(i, _)| i)
            .collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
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
    pub fn actor_claim(self) -> Option<Role> {
        match self {
            Action::Tax => Some(Role::Duke),
            Action::Assassinate { .. } => Some(Role::Assassin),
            Action::Steal { .. } => Some(Role::Captain),
            Action::Exchange => Some(Role::Ambassador),
            Action::Income | Action::ForeignAid | Action::Coup { .. } => None,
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

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Command {
    Act(Action),
    Pass,
    Challenge,
    Block { claim: Role },
    Prove { card: u8 },
    Concede,
    Lose { card: u8 },
    Return { cards: [u8; 2] },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pending {
    pub actor: u8,
    pub action: Action,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum ClaimKind {
    Action,
    Block { blocker: u8, claim: Role },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Cont {
    NextTurn,
    AfterActionClaimStands(Pending),
    CancelAction,
    ResolveAction(Pending),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Phase {
    AwaitAction,
    AwaitActionChallenge {
        pending: Pending,
        waiting: Vec<u8>,
    },
    AwaitProve {
        pending: Pending,
        challenger: u8,
        claim: Role,
        kind: ClaimKind,
    },
    AwaitBlock {
        pending: Pending,
        waiting: Vec<u8>,
    },
    AwaitBlockChallenge {
        pending: Pending,
        blocker: u8,
        claim: Role,
        waiting: Vec<u8>,
    },
    AwaitLose {
        player: u8,
        then: Cont,
    },
    AwaitExchange {
        player: u8,
    },
    GameOver {
        winner: u8,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Game {
    pub seed: u64,
    pub seq: u64,
    pub treasury: u16,
    pub turn: u8,
    pub deck: Vec<Role>,
    pub players: Vec<Player>,
    pub phase: Phase,
    rng: Rng,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum EngineError {
    #[error("wrong phase")]
    WrongPhase,
    #[error("not your turn")]
    NotYourTurn,
    #[error("illegal command")]
    Illegal,
    #[error("game over")]
    GameOver,
}

pub fn new_game(player_count: usize, seed: u64) -> Game {
    assert!((2..=6).contains(&player_count));
    let mut rng = Rng::new(seed);
    let mut deck = Vec::with_capacity(15);
    for role in Role::ALL {
        for _ in 0..ROLE_COPIES {
            deck.push(role);
        }
    }
    rng.shuffle(&mut deck);

    let mut players = Vec::with_capacity(player_count);
    for i in 0..player_count {
        let c1 = deck.pop().unwrap();
        let c2 = deck.pop().unwrap();
        let coins = if player_count == 2 {
            if i == 0 {
                1
            } else {
                2
            }
        } else {
            2
        };
        players.push(Player {
            coins,
            cards: vec![
                Card {
                    role: c1,
                    revealed: false,
                },
                Card {
                    role: c2,
                    revealed: false,
                },
            ],
        });
    }
    let spent: u16 = players.iter().map(|p| p.coins).sum();
    Game {
        seed,
        seq: 0,
        treasury: BANK - spent,
        turn: 0,
        deck,
        players,
        phase: Phase::AwaitAction,
        rng,
    }
}

pub fn living_ids(game: &Game) -> Vec<u8> {
    game.players
        .iter()
        .enumerate()
        .filter(|(_, p)| p.alive())
        .map(|(i, _)| i as u8)
        .collect()
}

pub fn winner_id(game: &Game) -> Option<u8> {
    let living = living_ids(game);
    if living.len() == 1 {
        Some(living[0])
    } else {
        None
    }
}

fn others_living(game: &Game, except: u8) -> Vec<u8> {
    living_ids(game)
        .into_iter()
        .filter(|id| *id != except)
        .collect()
}

fn take_from_treasury(game: &mut Game, actor: u8, want: u16) {
    let got = want.min(game.treasury);
    game.treasury -= got;
    game.players[actor as usize].coins += got;
}

fn pay_to_treasury(game: &mut Game, actor: u8, amount: u16) {
    game.players[actor as usize].coins -= amount;
    game.treasury += amount;
}

fn reveal_card(game: &mut Game, player: u8, card: usize) -> Result<(), EngineError> {
    let p = &mut game.players[player as usize];
    let c = p.cards.get_mut(card).ok_or(EngineError::Illegal)?;
    if c.revealed {
        return Err(EngineError::Illegal);
    }
    c.revealed = true;
    if !p.alive() {
        game.treasury += p.coins;
        p.coins = 0;
    }
    Ok(())
}

fn force_or_prompt_loss(game: &mut Game, player: u8, then: Cont) {
    if !game.players[player as usize].alive() {
        continue_after(game, then);
        return;
    }
    let open = game.players[player as usize].unrevealed_indices();
    if open.len() == 1 {
        let _ = reveal_card(game, player, open[0]);
        continue_after(game, then);
    } else {
        game.phase = Phase::AwaitLose { player, then };
    }
}

fn next_turn(game: &mut Game) {
    if let Some(w) = winner_id(game) {
        game.phase = Phase::GameOver { winner: w };
        return;
    }
    let n = game.players.len() as u8;
    let mut t = game.turn;
    for _ in 0..n {
        t = (t + 1) % n;
        if game.players[t as usize].alive() {
            game.turn = t;
            game.phase = Phase::AwaitAction;
            return;
        }
    }
    game.phase = Phase::GameOver { winner: game.turn };
}

fn begin_block_or_resolve(game: &mut Game, pending: Pending) {
    match pending.action {
        Action::ForeignAid => {
            let waiting = others_living(game, pending.actor);
            if waiting.is_empty() {
                resolve_action(game, pending);
            } else {
                game.phase = Phase::AwaitBlock { pending, waiting };
            }
        }
        Action::Assassinate { target } | Action::Steal { target } => {
            if game.players[target as usize].alive() {
                game.phase = Phase::AwaitBlock {
                    pending,
                    waiting: vec![target],
                };
            } else {
                next_turn(game);
            }
        }
        _ => resolve_action(game, pending),
    }
}

fn resolve_action(game: &mut Game, pending: Pending) {
    match pending.action {
        Action::Income => {
            take_from_treasury(game, pending.actor, 1);
            next_turn(game);
        }
        Action::ForeignAid => {
            take_from_treasury(game, pending.actor, 2);
            next_turn(game);
        }
        Action::Tax => {
            take_from_treasury(game, pending.actor, 3);
            next_turn(game);
        }
        Action::Coup { target } | Action::Assassinate { target } => {
            if game.players[target as usize].alive() {
                force_or_prompt_loss(game, target, Cont::NextTurn);
            } else {
                next_turn(game);
            }
        }
        Action::Steal { target } => {
            let take = 2.min(game.players[target as usize].coins);
            game.players[target as usize].coins -= take;
            game.players[pending.actor as usize].coins += take;
            next_turn(game);
        }
        Action::Exchange => {
            let player = pending.actor;
            for _ in 0..2 {
                if let Some(role) = game.deck.pop() {
                    game.players[player as usize].cards.push(Card {
                        role,
                        revealed: false,
                    });
                }
            }
            game.phase = Phase::AwaitExchange { player };
        }
    }
}

fn continue_after(game: &mut Game, then: Cont) {
    match then {
        Cont::NextTurn => next_turn(game),
        Cont::AfterActionClaimStands(pending) => begin_block_or_resolve(game, pending),
        Cont::CancelAction => next_turn(game),
        Cont::ResolveAction(pending) => resolve_action(game, pending),
    }
}

fn refund_if_assassinate(game: &mut Game, pending: &Pending) {
    if matches!(pending.action, Action::Assassinate { .. }) {
        let actor = pending.actor as usize;
        if game.treasury >= 3 {
            game.treasury -= 3;
            game.players[actor].coins += 3;
        }
    }
}

fn start_action(game: &mut Game, actor: u8, action: Action) -> Result<(), EngineError> {
    if game.players[actor as usize].coins >= 10 && !matches!(action, Action::Coup { .. }) {
        return Err(EngineError::Illegal);
    }
    match action {
        Action::Income => {
            resolve_action(game, Pending { actor, action });
        }
        Action::ForeignAid => {
            begin_block_or_resolve(game, Pending { actor, action });
        }
        Action::Coup { target } => {
            if game.players[actor as usize].coins < 7 {
                return Err(EngineError::Illegal);
            }
            if target == actor
                || !game
                    .players
                    .get(target as usize)
                    .map(|p| p.alive())
                    .unwrap_or(false)
            {
                return Err(EngineError::Illegal);
            }
            pay_to_treasury(game, actor, 7);
            resolve_action(game, Pending { actor, action });
        }
        Action::Tax | Action::Exchange => {
            let waiting = others_living(game, actor);
            let pending = Pending { actor, action };
            if waiting.is_empty() {
                resolve_action(game, pending);
            } else {
                game.phase = Phase::AwaitActionChallenge { pending, waiting };
            }
        }
        Action::Assassinate { target } => {
            if game.players[actor as usize].coins < 3 {
                return Err(EngineError::Illegal);
            }
            if target == actor
                || !game
                    .players
                    .get(target as usize)
                    .map(|p| p.alive())
                    .unwrap_or(false)
            {
                return Err(EngineError::Illegal);
            }
            pay_to_treasury(game, actor, 3);
            let waiting = others_living(game, actor);
            let pending = Pending { actor, action };
            if waiting.is_empty() {
                begin_block_or_resolve(game, pending);
            } else {
                game.phase = Phase::AwaitActionChallenge { pending, waiting };
            }
        }
        Action::Steal { target } => {
            if target == actor
                || !game
                    .players
                    .get(target as usize)
                    .map(|p| p.alive())
                    .unwrap_or(false)
            {
                return Err(EngineError::Illegal);
            }
            let waiting = others_living(game, actor);
            let pending = Pending { actor, action };
            if waiting.is_empty() {
                begin_block_or_resolve(game, pending);
            } else {
                game.phase = Phase::AwaitActionChallenge { pending, waiting };
            }
        }
    }
    Ok(())
}

fn block_claims(action: Action) -> &'static [Role] {
    match action {
        Action::ForeignAid => &[Role::Duke],
        Action::Steal { .. } => &[Role::Captain, Role::Ambassador],
        Action::Assassinate { .. } => &[Role::Contessa],
        _ => &[],
    }
}

pub fn legal_commands(game: &Game, player: u8) -> Vec<Command> {
    let Some(p) = game.players.get(player as usize) else {
        return vec![];
    };
    match &game.phase {
        Phase::GameOver { .. } => vec![],
        Phase::AwaitAction => {
            if game.turn != player || !p.alive() {
                return vec![];
            }
            let mut out = Vec::new();
            let coins = p.coins;
            if coins >= 10 {
                for t in living_ids(game) {
                    if t != player {
                        out.push(Command::Act(Action::Coup { target: t }));
                    }
                }
                return out;
            }
            out.push(Command::Act(Action::Income));
            out.push(Command::Act(Action::ForeignAid));
            out.push(Command::Act(Action::Tax));
            out.push(Command::Act(Action::Exchange));
            if coins >= 7 {
                for t in living_ids(game) {
                    if t != player {
                        out.push(Command::Act(Action::Coup { target: t }));
                    }
                }
            }
            if coins >= 3 {
                for t in living_ids(game) {
                    if t != player {
                        out.push(Command::Act(Action::Assassinate { target: t }));
                    }
                }
            }
            for t in living_ids(game) {
                if t != player {
                    out.push(Command::Act(Action::Steal { target: t }));
                }
            }
            out
        }
        Phase::AwaitActionChallenge { waiting, .. }
        | Phase::AwaitBlockChallenge { waiting, .. } => {
            if waiting.contains(&player) {
                vec![Command::Pass, Command::Challenge]
            } else {
                vec![]
            }
        }
        Phase::AwaitProve {
            pending,
            claim,
            kind,
            ..
        } => {
            let claimant = match kind {
                ClaimKind::Action => pending.actor,
                ClaimKind::Block { blocker, .. } => *blocker,
            };
            if player != claimant {
                return vec![];
            }
            let mut out = vec![Command::Concede];
            for (i, c) in p.cards.iter().enumerate() {
                if !c.revealed && c.role == *claim {
                    out.push(Command::Prove { card: i as u8 });
                }
            }
            out
        }
        Phase::AwaitBlock { pending, waiting } => {
            if !waiting.contains(&player) {
                return vec![];
            }
            let mut out = vec![Command::Pass];
            for claim in block_claims(pending.action) {
                out.push(Command::Block { claim: *claim });
            }
            out
        }
        Phase::AwaitLose { player: who, .. } => {
            if *who != player {
                return vec![];
            }
            p.unrevealed_indices()
                .into_iter()
                .map(|i| Command::Lose { card: i as u8 })
                .collect()
        }
        Phase::AwaitExchange { player: who } => {
            if *who != player {
                return vec![];
            }
            let n = p.cards.len();
            let mut out = Vec::new();
            for i in 0..n {
                for j in (i + 1)..n {
                    out.push(Command::Return {
                        cards: [i as u8, j as u8],
                    });
                }
            }
            out
        }
    }
}

pub fn apply(game: &mut Game, player: u8, cmd: Command) -> Result<(), EngineError> {
    if matches!(game.phase, Phase::GameOver { .. }) {
        return Err(EngineError::GameOver);
    }
    if !legal_commands(game, player).contains(&cmd) {
        return Err(match &game.phase {
            Phase::AwaitAction if game.turn != player => EngineError::NotYourTurn,
            _ => EngineError::Illegal,
        });
    }

    match cmd {
        Command::Act(action) => {
            start_action(game, player, action)?;
        }
        Command::Pass => match game.phase.clone() {
            Phase::AwaitActionChallenge {
                pending,
                mut waiting,
            } => {
                waiting.retain(|id| *id != player);
                if waiting.is_empty() {
                    begin_block_or_resolve(game, pending);
                } else {
                    game.phase = Phase::AwaitActionChallenge { pending, waiting };
                }
            }
            Phase::AwaitBlock {
                pending,
                mut waiting,
            } => {
                waiting.retain(|id| *id != player);
                if waiting.is_empty() {
                    resolve_action(game, pending);
                } else {
                    game.phase = Phase::AwaitBlock { pending, waiting };
                }
            }
            Phase::AwaitBlockChallenge {
                pending,
                blocker,
                claim,
                mut waiting,
            } => {
                waiting.retain(|id| *id != player);
                if waiting.is_empty() {
                    next_turn(game);
                } else {
                    game.phase = Phase::AwaitBlockChallenge {
                        pending,
                        blocker,
                        claim,
                        waiting,
                    };
                }
            }
            _ => return Err(EngineError::WrongPhase),
        },
        Command::Challenge => match game.phase.clone() {
            Phase::AwaitActionChallenge { pending, .. } => {
                let claim = pending.action.actor_claim().ok_or(EngineError::Illegal)?;
                game.phase = Phase::AwaitProve {
                    pending,
                    challenger: player,
                    claim,
                    kind: ClaimKind::Action,
                };
            }
            Phase::AwaitBlockChallenge {
                pending,
                blocker,
                claim,
                ..
            } => {
                game.phase = Phase::AwaitProve {
                    pending,
                    challenger: player,
                    claim,
                    kind: ClaimKind::Block { blocker, claim },
                };
            }
            _ => return Err(EngineError::WrongPhase),
        },
        Command::Block { claim } => match game.phase.clone() {
            Phase::AwaitBlock { pending, .. } => {
                let waiting = others_living(game, player);
                game.phase = Phase::AwaitBlockChallenge {
                    pending,
                    blocker: player,
                    claim,
                    waiting,
                };
            }
            _ => return Err(EngineError::WrongPhase),
        },
        Command::Prove { card } => match game.phase.clone() {
            Phase::AwaitProve {
                pending,
                challenger,
                claim,
                kind,
            } => {
                let claimant = match kind {
                    ClaimKind::Action => pending.actor,
                    ClaimKind::Block { blocker, .. } => blocker,
                };
                let _ = (claim, challenger);
                let role = game.players[claimant as usize].cards[card as usize].role;
                if role != claim {
                    return Err(EngineError::Illegal);
                }
                let revealed = game.players[claimant as usize].cards.remove(card as usize);
                game.deck.push(revealed.role);
                game.rng.shuffle(&mut game.deck);
                if let Some(draw) = game.deck.pop() {
                    game.players[claimant as usize].cards.push(Card {
                        role: draw,
                        revealed: false,
                    });
                }
                let then = match kind {
                    ClaimKind::Action => Cont::AfterActionClaimStands(pending),
                    ClaimKind::Block { .. } => Cont::CancelAction,
                };
                force_or_prompt_loss(game, challenger, then);
            }
            _ => return Err(EngineError::WrongPhase),
        },
        Command::Concede => match game.phase.clone() {
            Phase::AwaitProve { pending, kind, .. } => {
                let claimant = match kind {
                    ClaimKind::Action => pending.actor,
                    ClaimKind::Block { blocker, .. } => blocker,
                };
                match kind {
                    ClaimKind::Action => {
                        refund_if_assassinate(game, &pending);
                        force_or_prompt_loss(game, claimant, Cont::CancelAction);
                    }
                    ClaimKind::Block { .. } => {
                        force_or_prompt_loss(game, claimant, Cont::ResolveAction(pending));
                    }
                }
            }
            _ => return Err(EngineError::WrongPhase),
        },
        Command::Lose { card } => match game.phase.clone() {
            Phase::AwaitLose { player: who, then } => {
                reveal_card(game, who, card as usize)?;
                continue_after(game, then);
            }
            _ => return Err(EngineError::WrongPhase),
        },
        Command::Return { cards } => match game.phase.clone() {
            Phase::AwaitExchange { player: who } => {
                let mut idxs = [cards[0] as usize, cards[1] as usize];
                if idxs[0] == idxs[1] {
                    return Err(EngineError::Illegal);
                }
                idxs.sort_unstable();
                let p = &mut game.players[who as usize];
                if idxs[1] >= p.cards.len() {
                    return Err(EngineError::Illegal);
                }
                let b = p.cards.remove(idxs[1]);
                let a = p.cards.remove(idxs[0]);
                if a.revealed || b.revealed {
                    return Err(EngineError::Illegal);
                }
                game.deck.push(a.role);
                game.deck.push(b.role);
                game.rng.shuffle(&mut game.deck);
                next_turn(game);
            }
            _ => return Err(EngineError::WrongPhase),
        },
    }

    game.seq += 1;
    if winner_id(game).is_some()
        && !matches!(game.phase, Phase::GameOver { .. } | Phase::AwaitLose { .. })
    {
        if let Some(w) = winner_id(game) {
            game.phase = Phase::GameOver { winner: w };
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::invariants::check_game;

    fn pass_all(game: &mut Game) {
        loop {
            match game.phase.clone() {
                Phase::AwaitActionChallenge { waiting, .. }
                | Phase::AwaitBlock { waiting, .. }
                | Phase::AwaitBlockChallenge { waiting, .. } => {
                    if waiting.is_empty() {
                        break;
                    }
                    apply(game, waiting[0], Command::Pass).unwrap();
                }
                Phase::AwaitProve { pending, kind, .. } => {
                    let claimant = match kind {
                        ClaimKind::Action => pending.actor,
                        ClaimKind::Block { blocker, .. } => blocker,
                    };
                    apply(game, claimant, Command::Concede).unwrap();
                }
                Phase::AwaitLose { player, .. } => {
                    let card = game.players[player as usize].unrevealed_indices()[0] as u8;
                    apply(game, player, Command::Lose { card }).unwrap();
                }
                Phase::AwaitExchange { player } => {
                    apply(game, player, Command::Return { cards: [0, 1] }).unwrap();
                }
                _ => break,
            }
        }
    }

    #[test]
    fn income_adds_one_coin() {
        let mut g = new_game(4, 1);
        let before = g.players[0].coins;
        apply(&mut g, 0, Command::Act(Action::Income)).unwrap();
        assert_eq!(g.players[0].coins, before + 1);
        assert_eq!(g.turn, 1);
        check_game(&g).unwrap();
    }

    #[test]
    fn two_player_starting_coins() {
        let g = new_game(2, 7);
        assert_eq!(g.players[0].coins, 1);
        assert_eq!(g.players[1].coins, 2);
        check_game(&g).unwrap();
    }

    #[test]
    fn coup_forces_influence_loss() {
        let mut g = new_game(3, 3);
        g.players[0].coins = 7;
        g.treasury -= 5;
        apply(&mut g, 0, Command::Act(Action::Coup { target: 1 })).unwrap();
        pass_all(&mut g);
        assert_eq!(g.players[1].influence(), 1);
        check_game(&g).unwrap();
    }

    #[test]
    fn tax_all_pass_takes_three() {
        let mut g = new_game(3, 9);
        apply(&mut g, 0, Command::Act(Action::Tax)).unwrap();
        pass_all(&mut g);
        assert_eq!(g.players[0].coins, 5);
        check_game(&g).unwrap();
    }

    #[test]
    fn mandatory_coup_at_ten() {
        let mut g = new_game(3, 11);
        g.players[0].coins = 10;
        g.treasury -= 8;
        let legal = legal_commands(&g, 0);
        assert!(legal
            .iter()
            .all(|c| matches!(c, Command::Act(Action::Coup { .. }))));
        assert!(apply(&mut g, 0, Command::Act(Action::Income)).is_err());
    }

    #[test]
    fn random_pass_games_finish_and_hold_invariants() {
        for seed in 0..40 {
            let n = 2 + (seed as usize % 5);
            let mut g = new_game(n, seed + 100);
            let mut steps = 0;
            while !matches!(g.phase, Phase::GameOver { .. }) && steps < 400 {
                let actor = match &g.phase {
                    Phase::AwaitAction => g.turn,
                    Phase::AwaitActionChallenge { waiting, .. }
                    | Phase::AwaitBlock { waiting, .. }
                    | Phase::AwaitBlockChallenge { waiting, .. } => waiting[0],
                    Phase::AwaitProve { pending, kind, .. } => match kind {
                        ClaimKind::Action => pending.actor,
                        ClaimKind::Block { blocker, .. } => *blocker,
                    },
                    Phase::AwaitLose { player, .. } | Phase::AwaitExchange { player } => *player,
                    Phase::GameOver { .. } => break,
                };
                let legal = legal_commands(&g, actor);
                assert!(
                    !legal.is_empty(),
                    "deadlock seed={seed} phase={:?}",
                    g.phase
                );
                let cmd = if legal.iter().any(|c| matches!(c, Command::Pass)) {
                    Command::Pass
                } else if legal.iter().any(|c| matches!(c, Command::Concede)) {
                    Command::Concede
                } else if let Some(coup) = legal
                    .iter()
                    .find(|c| matches!(c, Command::Act(Action::Coup { .. })))
                {
                    coup.clone()
                } else if legal.iter().any(|c| matches!(c, Command::Act(Action::Tax))) {
                    Command::Act(Action::Tax)
                } else {
                    legal[0].clone()
                };
                apply(&mut g, actor, cmd).unwrap();
                check_game(&g).unwrap();
                steps += 1;
            }
            assert!(
                matches!(g.phase, Phase::GameOver { .. }),
                "game did not finish seed={seed} steps={steps}"
            );
        }
    }
}
