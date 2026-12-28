//! Invariants, player projections, canonical encoding, and chain termination.

use crate::engine::{legal_moves, successors};
use crate::model::{Action, Game, Phase, Role, MUST_COUP_COINS, ROLE_COUNT};
use std::collections::{HashSet, VecDeque};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Invariant {
    CardMultiset,
    CoinBounds,
    Deadlock,
    HiddenInfo,
    ChallengeBlockChain,
    Winner,
    MustCoup,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckFailure {
    pub invariant: Invariant,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectedPlayer {
    pub coins: u8,
    pub influence_count: u8,
    pub own_live: Option<[u8; ROLE_COUNT]>,
    pub revealed: [u8; ROLE_COUNT],
    pub eliminated: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectedState {
    pub viewer: u8,
    pub treasury: u8,
    pub bank: u8,
    pub deck_count: u8,
    pub actor: u8,
    pub players: Vec<ProjectedPlayer>,
    pub phase: ProjectedPhase,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProjectedPhase {
    Public(Phase),
    ExchangeDraw {
        actor: u8,
        keep: u8,
        left: u8,
        drawn_count: u8,
        own_held: Option<[u8; ROLE_COUNT]>,
    },
    ExchangeReturn {
        actor: u8,
        keep: u8,
        held_count: u8,
        own_held: Option<[u8; ROLE_COUNT]>,
    },
}

pub fn canonical_key(game: &Game) -> Vec<u8> {
    let mut key = Vec::with_capacity(96);
    key.push(game.n);
    key.extend_from_slice(&game.copies);
    key.push(game.bank);
    key.push(game.treasury);
    key.push(game.actor);
    for id in 0..game.n {
        let p = game.player(id);
        key.push(p.coins);
        key.extend_from_slice(&p.live);
        key.extend_from_slice(&p.revealed);
    }
    key.extend_from_slice(&game.deck);
    encode_phase(game.phase, &mut key);
    key
}

fn encode_phase(phase: Phase, key: &mut Vec<u8>) {
    match phase {
        Phase::AwaitAction => key.push(0),
        Phase::AwaitActionChallenge {
            action,
            claimed,
            pending,
        } => {
            key.push(1);
            encode_declared(action, key);
            key.push(claimed as u8);
            key.push(pending);
        }
        Phase::AwaitProve {
            claimant,
            challenger,
            claimed,
            source,
            action,
        } => {
            key.push(2);
            key.push(claimant);
            key.push(challenger);
            key.push(claimed as u8);
            key.push(source as u8);
            encode_declared(action, key);
        }
        Phase::AwaitProveRedraw {
            claimant,
            challenger,
            source,
            action,
        } => {
            key.push(3);
            key.push(claimant);
            key.push(challenger);
            key.push(source as u8);
            encode_declared(action, key);
        }
        Phase::AwaitBlock { action, pending } => {
            key.push(4);
            encode_declared(action, key);
            key.push(pending);
        }
        Phase::AwaitBlockChallenge {
            action,
            blocker,
            claimed,
            pending,
        } => {
            key.push(5);
            encode_declared(action, key);
            key.push(blocker);
            key.push(claimed as u8);
            key.push(pending);
        }
        Phase::AwaitLoseInfluence { player, then } => {
            key.push(6);
            key.push(player);
            encode_cont(then, key);
        }
        Phase::AwaitExchangeDraw {
            keep,
            left,
            drawn,
            held,
        } => {
            key.push(7);
            key.push(keep);
            key.push(left);
            key.extend_from_slice(&drawn);
            key.extend_from_slice(&held);
        }
        Phase::AwaitExchangeReturn { keep, held } => {
            key.push(8);
            key.push(keep);
            key.extend_from_slice(&held);
        }
        Phase::GameOver { winner } => {
            key.push(9);
            key.push(winner);
        }
    }
}

fn encode_declared(action: crate::model::Declared, key: &mut Vec<u8>) {
    key.push(action.kind as u8);
    key.push(action.target);
}

fn encode_cont(then: crate::model::Cont, key: &mut Vec<u8>) {
    match then {
        crate::model::Cont::EndTurn => key.push(0),
        crate::model::Cont::OpenBlockOrResolve(action) => {
            key.push(1);
            encode_declared(action, key);
        }
        crate::model::Cont::Resolve(action) => {
            key.push(2);
            encode_declared(action, key);
        }
        crate::model::Cont::Cancel(action) => {
            key.push(3);
            encode_declared(action, key);
        }
        crate::model::Cont::BlockSucceeded => key.push(4),
        crate::model::Cont::AfterFailedBlock(action) => {
            key.push(5);
            encode_declared(action, key);
        }
    }
}

pub fn project(game: &Game, viewer: u8) -> ProjectedState {
    let mut players = Vec::with_capacity(game.n as usize);
    for id in 0..game.n {
        let p = game.player(id);
        let own = id == viewer;
        let influence_count = game.influence_count(id);
        players.push(ProjectedPlayer {
            coins: p.coins,
            influence_count,
            own_live: if own {
                Some(visible_live(game, id))
            } else {
                None
            },
            revealed: p.revealed,
            eliminated: influence_count == 0,
        });
    }
    ProjectedState {
        viewer,
        treasury: game.treasury,
        bank: game.bank,
        deck_count: game.deck_n(),
        actor: game.actor,
        players,
        phase: project_phase(game, viewer),
    }
}

fn visible_live(game: &Game, id: u8) -> [u8; ROLE_COUNT] {
    match game.phase {
        Phase::AwaitExchangeDraw { held, .. } | Phase::AwaitExchangeReturn { held, .. }
            if game.actor == id =>
        {
            held
        }
        Phase::AwaitProveRedraw { claimant, .. } if claimant == id => game.player(id).live,
        _ => game.player(id).live,
    }
}

fn project_phase(game: &Game, viewer: u8) -> ProjectedPhase {
    match game.phase {
        Phase::AwaitExchangeDraw {
            keep,
            left,
            drawn,
            held,
        } => ProjectedPhase::ExchangeDraw {
            actor: game.actor,
            keep,
            left,
            drawn_count: drawn.iter().sum(),
            own_held: if viewer == game.actor {
                Some(held)
            } else {
                None
            },
        },
        Phase::AwaitExchangeReturn { keep, held } => ProjectedPhase::ExchangeReturn {
            actor: game.actor,
            keep,
            held_count: held.iter().sum(),
            own_held: if viewer == game.actor {
                Some(held)
            } else {
                None
            },
        },
        other => ProjectedPhase::Public(other),
    }
}

pub fn check_state(game: &Game) -> Result<(), CheckFailure> {
    check_cards(game)?;
    check_coins(game)?;
    check_winner_and_deadlock(game)?;
    check_must_coup(game)?;
    check_hidden_info(game)?;
    check_chain_termination(game)?;
    Ok(())
}

fn fail(invariant: Invariant, message: impl Into<String>) -> CheckFailure {
    CheckFailure {
        invariant,
        message: message.into(),
    }
}

fn check_cards(game: &Game) -> Result<(), CheckFailure> {
    let counts = game.card_counts();
    if counts != game.copies {
        return Err(fail(
            Invariant::CardMultiset,
            format!("card multiset {counts:?} != {:?}", game.copies),
        ));
    }
    for id in 0..game.n {
        let p = game.player(id);
        for (r, ((live, revealed), copies)) in p
            .live
            .iter()
            .zip(p.revealed.iter())
            .zip(game.copies.iter())
            .enumerate()
        {
            if *live > *copies || *revealed > *copies {
                return Err(fail(
                    Invariant::CardMultiset,
                    format!("player {id} holds more copies of role {r} than exist"),
                ));
            }
        }
        let accounted = match game.phase {
            Phase::AwaitProveRedraw { claimant, .. } if claimant == id => {
                p.live_n() + 1 + p.revealed_n()
            }
            Phase::AwaitExchangeDraw { keep, .. } | Phase::AwaitExchangeReturn { keep, .. }
                if game.actor == id =>
            {
                keep + p.revealed_n()
            }
            _ => p.live_n() + p.revealed_n(),
        };
        if accounted != 2 {
            return Err(fail(
                Invariant::CardMultiset,
                format!("player {id} accounts for {accounted} cards, expected 2"),
            ));
        }
    }
    Ok(())
}

fn check_coins(game: &Game) -> Result<(), CheckFailure> {
    if game.treasury > game.bank {
        return Err(fail(Invariant::CoinBounds, "treasury exceeds bank"));
    }
    for id in 0..game.n {
        let coins = game.player(id).coins;
        if coins > game.bank {
            return Err(fail(
                Invariant::CoinBounds,
                format!("player {id} coins {coins} exceed bank"),
            ));
        }
        if !game.is_alive(id) && coins != 0 {
            return Err(fail(
                Invariant::CoinBounds,
                format!("eliminated player {id} still holds {coins} coins"),
            ));
        }
    }
    if game.coin_sum() != game.bank as u16 {
        return Err(fail(
            Invariant::CoinBounds,
            format!("coin sum {} != bank {}", game.coin_sum(), game.bank),
        ));
    }
    Ok(())
}

fn check_winner_and_deadlock(game: &Game) -> Result<(), CheckFailure> {
    let living = game.living_count();
    match game.phase {
        Phase::GameOver { winner } => {
            if living != 1 || !game.is_alive(winner) {
                return Err(fail(
                    Invariant::Winner,
                    "terminal state must have exactly one living winner",
                ));
            }
            if !legal_moves(game).is_empty() {
                return Err(fail(
                    Invariant::Deadlock,
                    "terminal state still exposes legal moves",
                ));
            }
        }
        _ => {
            if living < 2 {
                return Err(fail(
                    Invariant::Winner,
                    "non-terminal state must have at least two living players",
                ));
            }
            if legal_moves(game).is_empty() {
                return Err(fail(
                    Invariant::Deadlock,
                    format!("no legal move in phase {:?}", game.phase),
                ));
            }
        }
    }
    Ok(())
}

fn check_must_coup(game: &Game) -> Result<(), CheckFailure> {
    if !matches!(game.phase, Phase::AwaitAction) {
        return Ok(());
    }
    if game.player(game.actor).coins < MUST_COUP_COINS {
        return Ok(());
    }
    for mv in legal_moves(game) {
        if !matches!(mv.action, Action::Coup { .. }) {
            return Err(fail(
                Invariant::MustCoup,
                "player with 10 or more coins may only Coup",
            ));
        }
    }
    Ok(())
}

fn check_hidden_info(game: &Game) -> Result<(), CheckFailure> {
    for viewer in 0..game.n {
        let view = project(game, viewer);
        if view.players[viewer as usize].own_live.is_none() {
            return Err(fail(
                Invariant::HiddenInfo,
                format!("viewer {viewer} cannot see own live cards"),
            ));
        }
        for id in 0..game.n {
            if id != viewer && view.players[id as usize].own_live.is_some() {
                return Err(fail(
                    Invariant::HiddenInfo,
                    format!("viewer {viewer} sees player {id} live cards"),
                ));
            }
        }
        match view.phase {
            ProjectedPhase::ExchangeDraw {
                own_held, actor, ..
            }
            | ProjectedPhase::ExchangeReturn {
                own_held, actor, ..
            } => {
                if viewer != actor && own_held.is_some() {
                    return Err(fail(
                        Invariant::HiddenInfo,
                        "exchange cards leaked to a non-actor",
                    ));
                }
                if viewer == actor && own_held.is_none() {
                    return Err(fail(
                        Invariant::HiddenInfo,
                        "exchanging player cannot see held cards",
                    ));
                }
            }
            ProjectedPhase::Public(_) => {}
        }
        if let Some(swapped) = hidden_swap_sibling(game, viewer) {
            if project(&swapped, viewer) != view {
                return Err(fail(
                    Invariant::HiddenInfo,
                    format!("projection for {viewer} changed after a hidden-card swap"),
                ));
            }
        }
    }
    Ok(())
}

fn hidden_swap_sibling(game: &Game, viewer: u8) -> Option<Game> {
    let mut next = *game;
    // Prefer swapping an opponent live card with a different deck role.
    for opp in 0..game.n {
        if opp == viewer {
            continue;
        }
        if matches!(
            game.phase,
            Phase::AwaitExchangeDraw { .. } | Phase::AwaitExchangeReturn { .. }
        ) && opp == game.actor
        {
            continue;
        }
        for live_role in Role::ALL {
            if game.player(opp).live[live_role.idx()] == 0 {
                continue;
            }
            for deck_role in Role::ALL {
                if deck_role == live_role || game.deck[deck_role.idx()] == 0 {
                    continue;
                }
                next.player_mut(opp).live[live_role.idx()] -= 1;
                next.player_mut(opp).live[deck_role.idx()] += 1;
                next.deck[deck_role.idx()] -= 1;
                next.deck[live_role.idx()] += 1;
                return Some(next);
            }
        }
    }
    if matches!(
        game.phase,
        Phase::AwaitExchangeDraw { .. } | Phase::AwaitExchangeReturn { .. }
    ) && viewer != game.actor
    {
        let held = match game.phase {
            Phase::AwaitExchangeDraw { held, .. } | Phase::AwaitExchangeReturn { held, .. } => held,
            _ => unreachable!(),
        };
        for held_role in Role::ALL {
            if held[held_role.idx()] == 0 {
                continue;
            }
            for deck_role in Role::ALL {
                if deck_role == held_role || game.deck[deck_role.idx()] == 0 {
                    continue;
                }
                match next.phase {
                    Phase::AwaitExchangeDraw { ref mut held, .. }
                    | Phase::AwaitExchangeReturn { ref mut held, .. } => {
                        held[held_role.idx()] -= 1;
                        held[deck_role.idx()] += 1;
                    }
                    _ => unreachable!(),
                }
                next.deck[deck_role.idx()] -= 1;
                next.deck[held_role.idx()] += 1;
                return Some(next);
            }
        }
    }
    None
}

fn check_chain_termination(game: &Game) -> Result<(), CheckFailure> {
    if !needs_resolution_walk(game.phase) {
        return Ok(());
    }
    let bound = 8 + 6 * game.n as usize;
    let mut seen = HashSet::new();
    let mut queue = VecDeque::new();
    queue.push_back((*game, 0usize));
    seen.insert(canonical_key(game));
    while let Some((state, depth)) = queue.pop_front() {
        if depth > bound {
            return Err(fail(
                Invariant::ChallengeBlockChain,
                format!("challenge/block chain exceeded {bound} steps"),
            ));
        }
        if !needs_resolution_walk(state.phase) {
            continue;
        }
        let succs = successors(&state);
        if succs.is_empty() {
            return Err(fail(
                Invariant::ChallengeBlockChain,
                "challenge/block chain reached a state with no successor",
            ));
        }
        for (_, next) in succs {
            if !needs_resolution_walk(next.phase) {
                continue;
            }
            let key = canonical_key(&next);
            if seen.insert(key) {
                queue.push_back((next, depth + 1));
            }
        }
    }
    Ok(())
}

fn needs_resolution_walk(phase: Phase) -> bool {
    matches!(
        phase,
        Phase::AwaitActionChallenge { .. }
            | Phase::AwaitProve { .. }
            | Phase::AwaitProveRedraw { .. }
            | Phase::AwaitBlock { .. }
            | Phase::AwaitBlockChallenge { .. }
            | Phase::AwaitLoseInfluence { .. }
            | Phase::AwaitExchangeDraw { .. }
            | Phase::AwaitExchangeReturn { .. }
    )
}
