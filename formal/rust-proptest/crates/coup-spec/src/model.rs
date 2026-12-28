//! Transition relation δ of the reference model.
//!
//! δ(s, p, c) =
//!   Reject(gameOver)                         if s is terminal
//!   Reject(unknownPlayer)                    if p ∉ players(s)
//!   Reject(eliminated)                       if influence(p) = ∅
//!   Step_φ(s, p, c)                          otherwise, by phase φ(s)

use crate::predicates::{
    alive, block_roles, can_afford_assassinate, can_afford_coup, claimed_role, eligible_blockers,
    is_blockable, living_except, must_coup, next_living, player, unique_winner,
};
use coup_obs::{
    draw_cards, err, shuffle, Action, ApplyResult, Card, ChallengeSource, Command, Continuation,
    EngineError, ErrorCode, GameState, Phase, PlayerId, PlayerState, Rng, Role, ASSASSINATE_COST,
    COUP_COST,
};

fn reject(code: ErrorCode, message: &str) -> ApplyResult {
    Err(err(code, message))
}

fn replace_player(state: &GameState, next: PlayerState) -> GameState {
    let mut out = state.clone();
    for player in &mut out.players {
        if player.id == next.id {
            *player = next;
            break;
        }
    }
    out
}

fn take_from_treasury(state: &GameState, amount: u32) -> (GameState, u32) {
    let taken = amount.min(state.treasury);
    let mut next = state.clone();
    next.treasury -= taken;
    (next, taken)
}

fn add_coins(state: &GameState, id: PlayerId, amount: u32) -> GameState {
    let mut player = player(state, id).expect("player").clone();
    player.coins += amount;
    replace_player(state, player)
}

fn pay_treasury(state: &GameState, id: PlayerId, amount: u32) -> GameState {
    let mut player = player(state, id).expect("player").clone();
    player.coins -= amount;
    let mut next = replace_player(state, player);
    next.treasury += amount;
    next
}

/// If exactly one living player remains, the game is over.
fn close_if_won(state: GameState) -> GameState {
    if let Some(winner) = unique_winner(&state) {
        let mut next = state;
        next.phase = Phase::GameOver { winner };
        next
    } else {
        state
    }
}

/// Advance to the next living player, unless the game has ended.
fn end_turn(state: GameState) -> GameState {
    if unique_winner(&state).is_some() {
        return close_if_won(state);
    }
    if matches!(state.phase, Phase::GameOver { .. }) {
        return state;
    }
    let actor = next_living(&state, state.actor).expect("living actor");
    let mut next = state;
    next.actor = actor;
    next.turn += 1;
    next.phase = Phase::AwaitAction { actor };
    next
}

fn return_coins_if_eliminated(state: GameState, id: PlayerId) -> GameState {
    let Some(p) = player(&state, id) else {
        return state;
    };
    if p.is_alive() || p.coins == 0 {
        return state;
    }
    let coins = p.coins;
    let mut cleared = p.clone();
    cleared.coins = 0;
    let mut next = replace_player(&state, cleared);
    next.treasury += coins;
    next
}

fn reveal_card(state: GameState, id: PlayerId, index: usize) -> GameState {
    let mut p = player(&state, id).expect("player").clone();
    let card = p.influences.remove(index);
    p.revealed.push(card);
    return_coins_if_eliminated(replace_player(&state, p), id)
}

/// Influence-loss operator Λ.
/// A player with two live cards chooses; a player with one card reveals it;
/// a player with zero cards is already eliminated.
fn lose_influence(state: GameState, id: PlayerId, then: Continuation) -> GameState {
    if unique_winner(&state).is_some() {
        return close_if_won(state);
    }
    let Some(p) = player(&state, id) else {
        return run_continuation(state, then);
    };
    if p.influences.is_empty() {
        return run_continuation(state, then);
    }
    if p.influences.len() == 1 {
        let next = reveal_card(state, id, 0);
        if unique_winner(&next).is_some() {
            return close_if_won(next);
        }
        return run_continuation(next, then);
    }
    let mut next = state;
    next.phase = Phase::AwaitLoseInfluence {
        actor: next.actor,
        player: id,
        then,
    };
    next
}

fn prove_and_replace(
    state: GameState,
    claimant: PlayerId,
    index: usize,
    rng: &mut Rng,
) -> GameState {
    let mut p = player(&state, claimant).expect("player").clone();
    let card = p.influences.remove(index);
    let mut court = state.deck.clone();
    court.push(card);
    let shuffled = shuffle(&court, rng);
    let (drawn, rest) = draw_cards(&shuffled, 1);
    p.influences.extend(drawn);
    let mut next = replace_player(&state, p);
    next.deck = rest;
    next
}

fn open_challenge_or_continue(state: GameState, actor: PlayerId, action: Action) -> GameState {
    match claimed_role(&action) {
        None => open_block_or_resolve(state, actor, action),
        Some(role) => {
            let pending = living_except(&state, actor);
            if pending.is_empty() {
                open_block_or_resolve(state, actor, action)
            } else {
                let mut next = state;
                next.phase = Phase::AwaitActionChallenge {
                    actor,
                    action,
                    claimed_role: role,
                    pending,
                };
                next
            }
        }
    }
}

fn open_block_or_resolve(state: GameState, actor: PlayerId, action: Action) -> GameState {
    if unique_winner(&state).is_some() {
        return close_if_won(state);
    }
    if !is_blockable(&action) {
        return resolve_action(state, actor, action);
    }
    let pending = eligible_blockers(&state, actor, &action);
    if pending.is_empty() {
        resolve_action(state, actor, action)
    } else {
        let mut next = state;
        next.phase = Phase::AwaitBlock {
            actor,
            action,
            pending,
        };
        next
    }
}

fn resolve_action(state: GameState, actor: PlayerId, action: Action) -> GameState {
    if unique_winner(&state).is_some() {
        return close_if_won(state);
    }
    match action {
        Action::Income => {
            let (taken_state, taken) = take_from_treasury(&state, 1);
            end_turn(add_coins(&taken_state, actor, taken))
        }
        Action::ForeignAid => {
            let (taken_state, taken) = take_from_treasury(&state, 2);
            end_turn(add_coins(&taken_state, actor, taken))
        }
        Action::Tax => {
            let (taken_state, taken) = take_from_treasury(&state, 3);
            end_turn(add_coins(&taken_state, actor, taken))
        }
        Action::Coup { target } | Action::Assassinate { target } => {
            if !alive(&state, target) {
                end_turn(state)
            } else {
                lose_influence(state, target, Continuation::EndTurn)
            }
        }
        Action::Steal { target } => {
            if !alive(&state, target) {
                return end_turn(state);
            }
            let thief = player(&state, actor).expect("actor").clone();
            let mut victim = player(&state, target).expect("target").clone();
            let amount = victim.coins.min(2);
            victim.coins -= amount;
            let after_victim = replace_player(&state, victim);
            let mut thief = thief;
            thief.coins += amount;
            end_turn(replace_player(&after_victim, thief))
        }
        Action::Exchange => {
            if state.deck.len() < 2 {
                return end_turn(state);
            }
            let (drawn, rest) = draw_cards(&state.deck, 2);
            let mut next = state;
            next.deck = rest;
            next.phase = Phase::AwaitExchange { actor, drawn };
            next
        }
    }
}

fn refund_assassinate(state: GameState, actor: PlayerId, action: &Action) -> GameState {
    if !matches!(action, Action::Assassinate { .. }) {
        return state;
    }
    let mut next = add_coins(&state, actor, ASSASSINATE_COST);
    next.treasury -= ASSASSINATE_COST;
    next
}

fn cancel_action(state: GameState, actor: PlayerId, action: &Action) -> GameState {
    end_turn(refund_assassinate(state, actor, action))
}

fn run_continuation(state: GameState, then: Continuation) -> GameState {
    if unique_winner(&state).is_some() {
        return close_if_won(state);
    }
    match then {
        Continuation::EndTurn => end_turn(state),
        Continuation::OpenBlockOrResolve { action, actor } => {
            open_block_or_resolve(state, actor, action)
        }
        Continuation::ResolveAction { action, actor } => resolve_action(state, actor, action),
        Continuation::CancelAction { action, actor } => cancel_action(state, actor, &action),
        Continuation::BlockSucceeded => end_turn(state),
        Continuation::AfterFailedBlockChallenge { action, actor } => {
            resolve_action(state, actor, action)
        }
    }
}

fn target_error(state: &GameState, actor: PlayerId, target: PlayerId) -> Option<EngineError> {
    if target == actor {
        return Some(err(ErrorCode::CannotTargetSelf, "cannot target yourself"));
    }
    match player(state, target) {
        None => Some(err(ErrorCode::InvalidTarget, "target is not in this game")),
        Some(p) if !p.is_alive() => Some(err(
            ErrorCode::InvalidTarget,
            "cannot target an eliminated player",
        )),
        Some(_) => None,
    }
}

fn apply_action(state: GameState, player_id: PlayerId, action: Action) -> ApplyResult {
    match &state.phase {
        Phase::AwaitAction { actor } if *actor == player_id => {}
        Phase::AwaitAction { .. } => {
            return reject(ErrorCode::NotActor, "only the current player may act")
        }
        _ => {
            return reject(
                ErrorCode::WrongPhase,
                "an action can only start on your turn",
            )
        }
    }
    if must_coup(&state, player_id) && !matches!(action, Action::Coup { .. }) {
        return reject(
            ErrorCode::MustCoup,
            "a player with 10 or more coins must Coup",
        );
    }
    if let Some(target) = action.target() {
        if let Some(error) = target_error(&state, player_id, target) {
            return Err(error);
        }
    }
    if matches!(action, Action::Coup { .. }) && !can_afford_coup(&state, player_id) {
        return reject(ErrorCode::InsufficientCoins, "Coup costs 7 coins");
    }
    if matches!(action, Action::Assassinate { .. }) && !can_afford_assassinate(&state, player_id) {
        return reject(ErrorCode::InsufficientCoins, "Assassinate costs 3 coins");
    }

    match action {
        Action::Coup { .. } => {
            let paid = pay_treasury(&state, player_id, COUP_COST);
            Ok(resolve_action(paid, player_id, action))
        }
        Action::Assassinate { .. } => {
            let paid = pay_treasury(&state, player_id, ASSASSINATE_COST);
            Ok(open_challenge_or_continue(paid, player_id, action))
        }
        Action::Income => Ok(resolve_action(state, player_id, action)),
        Action::ForeignAid => Ok(open_block_or_resolve(state, player_id, action)),
        Action::Tax | Action::Steal { .. } | Action::Exchange => {
            Ok(open_challenge_or_continue(state, player_id, action))
        }
    }
}

fn remove_pending(pending: &[PlayerId], player_id: PlayerId) -> Vec<PlayerId> {
    pending
        .iter()
        .copied()
        .filter(|id| *id != player_id)
        .collect()
}

fn apply_pass(state: GameState, player_id: PlayerId) -> ApplyResult {
    let phase = state.phase.clone();
    match &phase {
        Phase::AwaitActionChallenge {
            actor,
            action,
            pending,
            ..
        } => {
            if *actor == player_id {
                return reject(
                    ErrorCode::CannotChallengeSelf,
                    "the actor cannot pass their own claim window",
                );
            }
            if !pending.contains(&player_id) {
                return reject(
                    ErrorCode::AlreadyResponded,
                    "player has already responded or cannot respond",
                );
            }
            let next_pending = remove_pending(pending, player_id);
            if !next_pending.is_empty() {
                let mut next = state.clone();
                if let Phase::AwaitActionChallenge { pending, .. } = &mut next.phase {
                    *pending = next_pending;
                }
                Ok(next)
            } else {
                Ok(open_block_or_resolve(state, *actor, action.clone()))
            }
        }
        Phase::AwaitBlock {
            actor,
            action,
            pending,
        } => {
            if !pending.contains(&player_id) {
                return reject(
                    ErrorCode::AlreadyResponded,
                    "player has already responded or cannot block",
                );
            }
            let next_pending = remove_pending(pending, player_id);
            if !next_pending.is_empty() {
                let mut next = state.clone();
                if let Phase::AwaitBlock { pending, .. } = &mut next.phase {
                    *pending = next_pending;
                }
                Ok(next)
            } else {
                Ok(resolve_action(state, *actor, action.clone()))
            }
        }
        Phase::AwaitBlockChallenge {
            blocker, pending, ..
        } => {
            if *blocker == player_id {
                return reject(
                    ErrorCode::CannotChallengeSelf,
                    "the blocker cannot pass their own claim window",
                );
            }
            if !pending.contains(&player_id) {
                return reject(
                    ErrorCode::AlreadyResponded,
                    "player has already responded or cannot respond",
                );
            }
            let next_pending = remove_pending(pending, player_id);
            if !next_pending.is_empty() {
                let mut next = state.clone();
                if let Phase::AwaitBlockChallenge { pending, .. } = &mut next.phase {
                    *pending = next_pending;
                }
                Ok(next)
            } else {
                Ok(end_turn(state))
            }
        }
        _ => reject(
            ErrorCode::WrongPhase,
            "pass is only legal in a challenge or block window",
        ),
    }
}

fn apply_challenge(state: GameState, player_id: PlayerId) -> ApplyResult {
    let phase = state.phase.clone();
    match &phase {
        Phase::AwaitActionChallenge {
            actor,
            action,
            claimed_role,
            pending,
        } => {
            if *actor == player_id {
                return reject(
                    ErrorCode::CannotChallengeSelf,
                    "the actor cannot challenge their own claim",
                );
            }
            if !pending.contains(&player_id) {
                return reject(
                    ErrorCode::AlreadyResponded,
                    "challenge window is closed for this player",
                );
            }
            let mut next = state;
            next.phase = Phase::AwaitProve {
                claimant: *actor,
                challenger: player_id,
                claimed_role: *claimed_role,
                source: ChallengeSource::Action,
                action: action.clone(),
                actor: *actor,
            };
            Ok(next)
        }
        Phase::AwaitBlockChallenge {
            actor,
            action,
            blocker,
            claimed_role,
            pending,
        } => {
            if *blocker == player_id {
                return reject(
                    ErrorCode::CannotChallengeSelf,
                    "the blocker cannot challenge their own claim",
                );
            }
            if !pending.contains(&player_id) {
                return reject(
                    ErrorCode::AlreadyResponded,
                    "challenge window is closed for this player",
                );
            }
            let mut next = state;
            next.phase = Phase::AwaitProve {
                claimant: *blocker,
                challenger: player_id,
                claimed_role: *claimed_role,
                source: ChallengeSource::Block,
                action: action.clone(),
                actor: *actor,
            };
            Ok(next)
        }
        _ => reject(
            ErrorCode::WrongPhase,
            "challenge is only legal in a challenge window",
        ),
    }
}

fn apply_block(state: GameState, player_id: PlayerId, role: Role) -> ApplyResult {
    let phase = state.phase.clone();
    let Phase::AwaitBlock {
        actor,
        action,
        pending,
    } = &phase
    else {
        return reject(
            ErrorCode::WrongPhase,
            "block is only legal in a block window",
        );
    };
    if !pending.contains(&player_id) {
        return reject(
            ErrorCode::NotEligibleToBlock,
            "player cannot block this action",
        );
    }
    if !block_roles(action.kind()).contains(&role) {
        return reject(
            ErrorCode::InvalidBlockRole,
            "that role cannot block this action",
        );
    }
    let next_pending = living_except(&state, player_id);
    if next_pending.is_empty() {
        return Ok(end_turn(state));
    }
    let mut next = state;
    next.phase = Phase::AwaitBlockChallenge {
        actor: *actor,
        action: action.clone(),
        blocker: player_id,
        claimed_role: role,
        pending: next_pending,
    };
    Ok(next)
}

fn apply_prove(
    state: GameState,
    player_id: PlayerId,
    influence_index: usize,
    rng: &mut Rng,
) -> ApplyResult {
    let Phase::AwaitProve {
        claimant,
        challenger,
        claimed_role,
        source,
        action,
        actor,
    } = state.phase.clone()
    else {
        return reject(
            ErrorCode::WrongPhase,
            "prove is only legal after a challenge",
        );
    };
    if claimant != player_id {
        return reject(ErrorCode::NotActor, "only the challenged player may prove");
    }
    let Some(p) = player(&state, player_id) else {
        return reject(ErrorCode::UnknownPlayer, "player is not in this game");
    };
    let Some(card) = p.influences.get(influence_index) else {
        return reject(
            ErrorCode::InvalidInfluenceIndex,
            "influence index is out of range",
        );
    };
    if card.role != claimed_role {
        return reject(
            ErrorCode::CannotProve,
            "that card does not match the claimed role",
        );
    }
    let proved = prove_and_replace(state, player_id, influence_index, rng);
    let then = match source {
        ChallengeSource::Action => Continuation::OpenBlockOrResolve { action, actor },
        ChallengeSource::Block => Continuation::BlockSucceeded,
    };
    Ok(lose_influence(proved, challenger, then))
}

fn apply_concede(state: GameState, player_id: PlayerId) -> ApplyResult {
    let Phase::AwaitProve {
        claimant,
        source,
        action,
        actor,
        ..
    } = state.phase.clone()
    else {
        return reject(
            ErrorCode::WrongPhase,
            "concede is only legal after a challenge",
        );
    };
    if claimant != player_id {
        return reject(
            ErrorCode::NotActor,
            "only the challenged player may concede",
        );
    }
    match source {
        ChallengeSource::Action => {
            let refunded = refund_assassinate(state, actor, &action);
            Ok(lose_influence(refunded, claimant, Continuation::EndTurn))
        }
        ChallengeSource::Block => Ok(lose_influence(
            state,
            claimant,
            Continuation::AfterFailedBlockChallenge { action, actor },
        )),
    }
}

fn apply_reveal(state: GameState, player_id: PlayerId, influence_index: usize) -> ApplyResult {
    let Phase::AwaitLoseInfluence {
        player: loser,
        then,
        ..
    } = state.phase.clone()
    else {
        return reject(
            ErrorCode::WrongPhase,
            "reveal is only legal when losing influence",
        );
    };
    if loser != player_id {
        return reject(ErrorCode::NotActor, "only the losing player may reveal");
    }
    let Some(p) = player(&state, player_id) else {
        return reject(ErrorCode::UnknownPlayer, "player is not in this game");
    };
    if p.influences.get(influence_index).is_none() {
        return reject(
            ErrorCode::InvalidInfluenceIndex,
            "influence index is out of range",
        );
    }
    let next = reveal_card(state, player_id, influence_index);
    Ok(run_continuation(next, then))
}

fn apply_return_cards(
    state: GameState,
    player_id: PlayerId,
    card_ids: [u8; 2],
    rng: &mut Rng,
) -> ApplyResult {
    let Phase::AwaitExchange { actor, drawn } = state.phase.clone() else {
        return reject(
            ErrorCode::WrongPhase,
            "returnCards is only legal during Exchange",
        );
    };
    if actor != player_id {
        return reject(
            ErrorCode::NotActor,
            "only the exchanging player may return cards",
        );
    }
    if card_ids[0] == card_ids[1] {
        return reject(
            ErrorCode::InvalidReturnCards,
            "must return two distinct cards",
        );
    }
    let p = player(&state, player_id).expect("actor").clone();
    let mut pool: Vec<Card> = p.influences.clone();
    pool.extend(drawn);
    let first = pool.iter().find(|c| c.id == card_ids[0]).copied();
    let second = pool.iter().find(|c| c.id == card_ids[1]).copied();
    let (Some(first), Some(second)) = (first, second) else {
        return reject(
            ErrorCode::InvalidReturnCards,
            "returned cards must come from the exchange pool",
        );
    };
    let keep: Vec<Card> = pool
        .into_iter()
        .filter(|c| c.id != card_ids[0] && c.id != card_ids[1])
        .collect();
    if keep.len() != p.influences.len() {
        return reject(
            ErrorCode::InvalidReturnCards,
            "exchange must keep the same influence count",
        );
    }
    let mut court = state.deck.clone();
    court.push(first);
    court.push(second);
    let shuffled = shuffle(&court, rng);
    let mut next_player = p;
    next_player.influences = keep;
    let mut next = replace_player(&state, next_player);
    next.deck = shuffled;
    next.phase = Phase::AwaitAction { actor: player_id };
    Ok(end_turn(next))
}

/// δ(s, p, c). The input state is not mutated.
pub fn apply(
    state: &GameState,
    player_id: PlayerId,
    command: &Command,
    rng: &mut Rng,
) -> ApplyResult {
    if matches!(state.phase, Phase::GameOver { .. }) {
        return reject(ErrorCode::GameOver, "the game is over");
    }
    match player(state, player_id) {
        None => return reject(ErrorCode::UnknownPlayer, "player is not in this game"),
        Some(p) if !p.is_alive() => {
            return reject(ErrorCode::Eliminated, "eliminated players cannot act")
        }
        Some(_) => {}
    }

    let snapshot = state.clone();
    match command {
        Command::Income
        | Command::ForeignAid
        | Command::Tax
        | Command::Exchange
        | Command::Coup { .. }
        | Command::Assassinate { .. }
        | Command::Steal { .. } => apply_action(
            snapshot,
            player_id,
            command.as_action().expect("action command"),
        ),
        Command::Pass => apply_pass(snapshot, player_id),
        Command::Challenge => apply_challenge(snapshot, player_id),
        Command::Block { role } => apply_block(snapshot, player_id, *role),
        Command::Prove { influence_index } => {
            apply_prove(snapshot, player_id, *influence_index, rng)
        }
        Command::Concede => apply_concede(snapshot, player_id),
        Command::Reveal { influence_index } => apply_reveal(snapshot, player_id, *influence_index),
        Command::ReturnCards { card_ids } => {
            apply_return_cards(snapshot, player_id, *card_ids, rng)
        }
    }
}
