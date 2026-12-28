use crate::query::{
    claimed_role_for_action, get_player, is_blockable, legal_block_roles, living_players,
    next_living_actor, other_living_ids, replace_player, require_player,
};
use crate::rng::{draw_cards, shuffle, Rng};
use crate::types::{
    Action, ApplyResult, Card, ChallengeSource, Command, Continuation, ErrorCode, GameState, Phase,
    Role, ASSASSINATE_COST, COUP_COST, MUST_COUP_COINS,
};

fn take_treasury(state: &GameState, amount: i32) -> (GameState, i32) {
    let taken = amount.min(state.treasury);
    let mut next = state.clone();
    next.treasury -= taken;
    (next, taken)
}

fn add_coins(state: &GameState, player_id: &str, amount: i32) -> GameState {
    let mut player = require_player(state, player_id).clone();
    player.coins += amount;
    replace_player(state, player)
}

fn pay_to_treasury(state: &GameState, player_id: &str, amount: i32) -> GameState {
    let mut player = require_player(state, player_id).clone();
    player.coins -= amount;
    let mut next = replace_player(state, player);
    next.treasury += amount;
    next
}

fn living_winner(state: &GameState) -> Option<String> {
    let living = living_players(state);
    if living.len() == 1 {
        Some(living[0].id.clone())
    } else {
        None
    }
}

fn end_turn(state: &GameState) -> GameState {
    if let Some(winner) = living_winner(state) {
        let mut next = state.clone();
        next.phase = Phase::GameOver { winner };
        return next;
    }
    if matches!(state.phase, Phase::GameOver { .. }) {
        return state.clone();
    }
    let actor = next_living_actor(state, &state.actor);
    let mut next = state.clone();
    next.actor = actor.clone();
    next.turn += 1;
    next.phase = Phase::AwaitAction { actor };
    next
}

fn eliminate_if_dead(state: &GameState, player_id: &str) -> GameState {
    let player = require_player(state, player_id);
    if player.alive() || player.coins == 0 {
        return state.clone();
    }
    let coins = player.coins;
    let mut next_player = player.clone();
    next_player.coins = 0;
    let mut next = replace_player(state, next_player);
    next.treasury += coins;
    next
}

fn reveal_influence(state: &GameState, player_id: &str, influence_index: usize) -> GameState {
    let player = require_player(state, player_id);
    let card = player.influences[influence_index].clone();
    let mut next_player = player.clone();
    next_player.influences.remove(influence_index);
    next_player.revealed.push(card);
    eliminate_if_dead(&replace_player(state, next_player), player_id)
}

fn lose_influence(state: &GameState, player_id: &str, then: Continuation) -> GameState {
    if let Some(winner) = living_winner(state) {
        let mut next = state.clone();
        next.phase = Phase::GameOver { winner };
        return next;
    }
    let Some(player) = get_player(state, player_id) else {
        return run_continuation(state, then);
    };
    if player.influences.is_empty() {
        return run_continuation(state, then);
    }
    if player.influences.len() == 1 {
        let next = reveal_influence(state, player_id, 0);
        if let Some(winner) = living_winner(&next) {
            let mut finished = next;
            finished.phase = Phase::GameOver { winner };
            return finished;
        }
        return run_continuation(&next, then);
    }
    let mut next = state.clone();
    next.phase = Phase::AwaitLoseInfluence {
        actor: state.actor.clone(),
        player: player_id.to_string(),
        then,
    };
    next
}

fn prove_claim(state: &GameState, claimant: &str, influence_index: usize, rng: &mut dyn Rng) -> GameState {
    let player = require_player(state, claimant);
    let card = player.influences[influence_index].clone();
    let mut influences = player.influences.clone();
    influences.remove(influence_index);
    let mut returned = state.deck.clone();
    returned.push(card);
    let shuffled = shuffle(&returned, rng);
    let (drawn, deck) = draw_cards(&shuffled, 1);
    influences.extend(drawn);
    let mut next_player = player.clone();
    next_player.influences = influences;
    let mut next = replace_player(state, next_player);
    next.deck = deck;
    next
}

fn open_challenge_or_continue(state: &GameState, actor: &str, action: Action) -> GameState {
    let Some(claimed_role) = claimed_role_for_action(&action) else {
        return open_block_or_resolve(state, actor, action);
    };
    let pending = other_living_ids(state, actor);
    if pending.is_empty() {
        return open_block_or_resolve(state, actor, action);
    }
    let mut next = state.clone();
    next.phase = Phase::AwaitActionChallenge {
        actor: actor.to_string(),
        action,
        claimed_role,
        pending,
    };
    next
}

fn eligible_blockers(state: &GameState, actor: &str, action: &Action) -> Vec<String> {
    match action {
        Action::ForeignAid => other_living_ids(state, actor),
        Action::Steal { target } | Action::Assassinate { target } => {
            if let Some(player) = get_player(state, target) {
                if player.alive() {
                    return vec![target.clone()];
                }
            }
            Vec::new()
        }
        _ => Vec::new(),
    }
}

fn open_block_or_resolve(state: &GameState, actor: &str, action: Action) -> GameState {
    if let Some(winner) = living_winner(state) {
        let mut next = state.clone();
        next.phase = Phase::GameOver { winner };
        return next;
    }
    if !is_blockable(&action) {
        return resolve_action(state, actor, action);
    }
    let pending = eligible_blockers(state, actor, &action);
    if pending.is_empty() {
        return resolve_action(state, actor, action);
    }
    let mut next = state.clone();
    next.phase = Phase::AwaitBlock {
        actor: actor.to_string(),
        action,
        pending,
    };
    next
}

fn resolve_action(state: &GameState, actor: &str, action: Action) -> GameState {
    if let Some(winner) = living_winner(state) {
        let mut next = state.clone();
        next.phase = Phase::GameOver { winner };
        return next;
    }
    match action {
        Action::Income => {
            let (taken_state, taken) = take_treasury(state, 1);
            end_turn(&add_coins(&taken_state, actor, taken))
        }
        Action::ForeignAid => {
            let (taken_state, taken) = take_treasury(state, 2);
            end_turn(&add_coins(&taken_state, actor, taken))
        }
        Action::Tax => {
            let (taken_state, taken) = take_treasury(state, 3);
            end_turn(&add_coins(&taken_state, actor, taken))
        }
        Action::Coup { target } | Action::Assassinate { target } => {
            match get_player(state, &target) {
                Some(player) if player.alive() => {
                    lose_influence(state, &target, Continuation::EndTurn)
                }
                _ => end_turn(state),
            }
        }
        Action::Steal { target } => {
            let thief = require_player(state, actor).clone();
            match get_player(state, &target) {
                Some(player) if player.alive() => {
                    let amount = 2.min(player.coins);
                    let mut target_player = player.clone();
                    target_player.coins -= amount;
                    let after_target = replace_player(state, target_player);
                    let mut thief_next = thief;
                    thief_next.coins += amount;
                    end_turn(&replace_player(&after_target, thief_next))
                }
                _ => end_turn(state),
            }
        }
        Action::Exchange => {
            if state.deck.len() < 2 {
                return end_turn(state);
            }
            let (drawn, deck) = draw_cards(&state.deck, 2);
            let mut next = state.clone();
            next.deck = deck;
            next.phase = Phase::AwaitExchange {
                actor: actor.to_string(),
                drawn,
            };
            next
        }
    }
}

fn refund_assassinate(state: &GameState, actor: &str, action: &Action) -> GameState {
    if !matches!(action, Action::Assassinate { .. }) {
        return state.clone();
    }
    let mut next = add_coins(state, actor, ASSASSINATE_COST);
    next.treasury -= ASSASSINATE_COST;
    next
}

fn cancel_action(state: &GameState, actor: &str, action: &Action) -> GameState {
    end_turn(&refund_assassinate(state, actor, action))
}

fn run_continuation(state: &GameState, then: Continuation) -> GameState {
    if let Some(winner) = living_winner(state) {
        let mut next = state.clone();
        next.phase = Phase::GameOver { winner };
        return next;
    }
    match then {
        Continuation::EndTurn => end_turn(state),
        Continuation::OpenBlockOrResolve { action, actor } => {
            open_block_or_resolve(state, &actor, action)
        }
        Continuation::ResolveAction { action, actor } => resolve_action(state, &actor, action),
        Continuation::CancelAction { action, actor } => cancel_action(state, &actor, &action),
        Continuation::BlockSucceeded => end_turn(state),
        Continuation::AfterFailedBlockChallenge { action, actor } => {
            resolve_action(state, &actor, action)
        }
    }
}

fn require_living_actor(state: &GameState, player_id: &str) -> Option<ApplyResult> {
    match get_player(state, player_id) {
        None => Some(ApplyResult::err(
            ErrorCode::UnknownPlayer,
            "player is not in this game",
        )),
        Some(player) if !player.alive() => Some(ApplyResult::err(
            ErrorCode::Eliminated,
            "eliminated players cannot act",
        )),
        Some(_) => None,
    }
}

fn target_error(state: &GameState, actor: &str, target: &str) -> Option<ApplyResult> {
    if target == actor {
        return Some(ApplyResult::err(
            ErrorCode::CannotTargetSelf,
            "cannot target yourself",
        ));
    }
    match get_player(state, target) {
        None => Some(ApplyResult::err(
            ErrorCode::InvalidTarget,
            "target is not in this game",
        )),
        Some(player) if !player.alive() => Some(ApplyResult::err(
            ErrorCode::InvalidTarget,
            "cannot target an eliminated player",
        )),
        Some(_) => None,
    }
}

fn apply_action(state: &GameState, player_id: &str, command: Action) -> ApplyResult {
    let Phase::AwaitAction { actor } = &state.phase else {
        return ApplyResult::err(ErrorCode::WrongPhase, "an action can only start on your turn");
    };
    if actor != player_id {
        return ApplyResult::err(ErrorCode::NotActor, "only the current player may act");
    }
    let actor_state = require_player(state, player_id);
    if actor_state.coins >= MUST_COUP_COINS && !matches!(command, Action::Coup { .. }) {
        return ApplyResult::err(
            ErrorCode::MustCoup,
            "a player with 10 or more coins must Coup",
        );
    }
    if let Some(target) = command.target() {
        if let Some(err) = target_error(state, player_id, target) {
            return err;
        }
    }
    if matches!(command, Action::Coup { .. }) && actor_state.coins < COUP_COST {
        return ApplyResult::err(ErrorCode::InsufficientCoins, "Coup costs 7 coins");
    }
    if matches!(command, Action::Assassinate { .. }) && actor_state.coins < ASSASSINATE_COST {
        return ApplyResult::err(ErrorCode::InsufficientCoins, "Assassinate costs 3 coins");
    }

    if matches!(command, Action::Coup { .. }) {
        let next = pay_to_treasury(state, player_id, COUP_COST);
        return ApplyResult::ok(resolve_action(&next, player_id, command));
    }
    if matches!(command, Action::Assassinate { .. }) {
        let next = pay_to_treasury(state, player_id, ASSASSINATE_COST);
        return ApplyResult::ok(open_challenge_or_continue(&next, player_id, command));
    }
    if matches!(command, Action::Income) {
        return ApplyResult::ok(resolve_action(state, player_id, command));
    }
    if matches!(command, Action::ForeignAid) {
        return ApplyResult::ok(open_block_or_resolve(state, player_id, command));
    }
    ApplyResult::ok(open_challenge_or_continue(state, player_id, command))
}

fn remove_pending(pending: &[String], player_id: &str) -> Vec<String> {
    pending
        .iter()
        .filter(|id| id.as_str() != player_id)
        .cloned()
        .collect()
}

fn apply_pass(state: &GameState, player_id: &str) -> ApplyResult {
    match &state.phase {
        Phase::AwaitActionChallenge {
            actor,
            action,
            pending,
            ..
        } => {
            if actor == player_id {
                return ApplyResult::err(
                    ErrorCode::CannotChallengeSelf,
                    "the actor cannot pass their own claim window",
                );
            }
            if !pending.iter().any(|id| id == player_id) {
                return ApplyResult::err(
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
                return ApplyResult::ok(next);
            }
            ApplyResult::ok(open_block_or_resolve(state, actor, action.clone()))
        }
        Phase::AwaitBlock {
            actor,
            action,
            pending,
        } => {
            if !pending.iter().any(|id| id == player_id) {
                return ApplyResult::err(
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
                return ApplyResult::ok(next);
            }
            ApplyResult::ok(resolve_action(state, actor, action.clone()))
        }
        Phase::AwaitBlockChallenge {
            blocker, pending, ..
        } => {
            if blocker == player_id {
                return ApplyResult::err(
                    ErrorCode::CannotChallengeSelf,
                    "the blocker cannot pass their own claim window",
                );
            }
            if !pending.iter().any(|id| id == player_id) {
                return ApplyResult::err(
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
                return ApplyResult::ok(next);
            }
            ApplyResult::ok(end_turn(state))
        }
        _ => ApplyResult::err(
            ErrorCode::WrongPhase,
            "pass is only legal in a challenge or block window",
        ),
    }
}

fn apply_challenge(state: &GameState, player_id: &str) -> ApplyResult {
    match &state.phase {
        Phase::AwaitActionChallenge {
            actor,
            action,
            claimed_role,
            pending,
        } => {
            if actor == player_id {
                return ApplyResult::err(
                    ErrorCode::CannotChallengeSelf,
                    "the actor cannot challenge their own claim",
                );
            }
            if !pending.iter().any(|id| id == player_id) {
                return ApplyResult::err(
                    ErrorCode::AlreadyResponded,
                    "challenge window is closed for this player",
                );
            }
            let mut next = state.clone();
            next.phase = Phase::AwaitProve {
                claimant: actor.clone(),
                challenger: player_id.to_string(),
                claimed_role: *claimed_role,
                source: ChallengeSource::Action,
                action: action.clone(),
                actor: actor.clone(),
            };
            ApplyResult::ok(next)
        }
        Phase::AwaitBlockChallenge {
            actor,
            action,
            blocker,
            claimed_role,
            pending,
        } => {
            if blocker == player_id {
                return ApplyResult::err(
                    ErrorCode::CannotChallengeSelf,
                    "the blocker cannot challenge their own claim",
                );
            }
            if !pending.iter().any(|id| id == player_id) {
                return ApplyResult::err(
                    ErrorCode::AlreadyResponded,
                    "challenge window is closed for this player",
                );
            }
            let mut next = state.clone();
            next.phase = Phase::AwaitProve {
                claimant: blocker.clone(),
                challenger: player_id.to_string(),
                claimed_role: *claimed_role,
                source: ChallengeSource::Block,
                action: action.clone(),
                actor: actor.clone(),
            };
            ApplyResult::ok(next)
        }
        _ => ApplyResult::err(
            ErrorCode::WrongPhase,
            "challenge is only legal in a challenge window",
        ),
    }
}

fn apply_block(state: &GameState, player_id: &str, role: Role) -> ApplyResult {
    let Phase::AwaitBlock {
        actor,
        action,
        pending,
    } = &state.phase
    else {
        return ApplyResult::err(ErrorCode::WrongPhase, "block is only legal in a block window");
    };
    if !pending.iter().any(|id| id == player_id) {
        return ApplyResult::err(ErrorCode::NotEligibleToBlock, "player cannot block this action");
    }
    if !legal_block_roles(action).contains(&role) {
        return ApplyResult::err(ErrorCode::InvalidBlockRole, "that role cannot block this action");
    }
    let pending_challenge = other_living_ids(state, player_id);
    if pending_challenge.is_empty() {
        return ApplyResult::ok(end_turn(state));
    }
    let mut next = state.clone();
    next.phase = Phase::AwaitBlockChallenge {
        actor: actor.clone(),
        action: action.clone(),
        blocker: player_id.to_string(),
        claimed_role: role,
        pending: pending_challenge,
    };
    ApplyResult::ok(next)
}

fn apply_prove(
    state: &GameState,
    player_id: &str,
    influence_index: usize,
    rng: &mut dyn Rng,
) -> ApplyResult {
    let Phase::AwaitProve {
        claimant,
        challenger,
        claimed_role,
        source,
        action,
        actor,
    } = &state.phase
    else {
        return ApplyResult::err(ErrorCode::WrongPhase, "prove is only legal after a challenge");
    };
    if claimant != player_id {
        return ApplyResult::err(ErrorCode::NotActor, "only the challenged player may prove");
    }
    let player = require_player(state, player_id);
    let Some(card) = player.influences.get(influence_index) else {
        return ApplyResult::err(
            ErrorCode::InvalidInfluenceIndex,
            "influence index is out of range",
        );
    };
    if card.role != *claimed_role {
        return ApplyResult::err(ErrorCode::CannotProve, "that card does not match the claimed role");
    }
    let proved = prove_claim(state, player_id, influence_index, rng);
    let then = match source {
        ChallengeSource::Action => Continuation::OpenBlockOrResolve {
            action: action.clone(),
            actor: actor.clone(),
        },
        ChallengeSource::Block => Continuation::BlockSucceeded,
    };
    ApplyResult::ok(lose_influence(&proved, challenger, then))
}

fn apply_concede(state: &GameState, player_id: &str) -> ApplyResult {
    let Phase::AwaitProve {
        claimant,
        source,
        action,
        actor,
        ..
    } = &state.phase
    else {
        return ApplyResult::err(ErrorCode::WrongPhase, "concede is only legal after a challenge");
    };
    if claimant != player_id {
        return ApplyResult::err(ErrorCode::NotActor, "only the challenged player may concede");
    }
    if matches!(source, ChallengeSource::Action) {
        let refunded = refund_assassinate(state, actor, action);
        return ApplyResult::ok(lose_influence(&refunded, claimant, Continuation::EndTurn));
    }
    ApplyResult::ok(lose_influence(
        state,
        claimant,
        Continuation::AfterFailedBlockChallenge {
            action: action.clone(),
            actor: actor.clone(),
        },
    ))
}

fn apply_reveal(state: &GameState, player_id: &str, influence_index: usize) -> ApplyResult {
    let Phase::AwaitLoseInfluence { player, then, .. } = &state.phase else {
        return ApplyResult::err(
            ErrorCode::WrongPhase,
            "reveal is only legal when losing influence",
        );
    };
    if player != player_id {
        return ApplyResult::err(ErrorCode::NotActor, "only the losing player may reveal");
    }
    let target = require_player(state, player_id);
    if target.influences.get(influence_index).is_none() {
        return ApplyResult::err(
            ErrorCode::InvalidInfluenceIndex,
            "influence index is out of range",
        );
    }
    let next = reveal_influence(state, player_id, influence_index);
    ApplyResult::ok(run_continuation(&next, then.clone()))
}

fn apply_return_cards(
    state: &GameState,
    player_id: &str,
    card_ids: &[String; 2],
    rng: &mut dyn Rng,
) -> ApplyResult {
    let Phase::AwaitExchange { actor, drawn } = &state.phase else {
        return ApplyResult::err(
            ErrorCode::WrongPhase,
            "returnCards is only legal during Exchange",
        );
    };
    if actor != player_id {
        return ApplyResult::err(
            ErrorCode::NotActor,
            "only the exchanging player may return cards",
        );
    }
    if card_ids[0] == card_ids[1] {
        return ApplyResult::err(ErrorCode::InvalidReturnCards, "must return two distinct cards");
    }
    let player = require_player(state, player_id);
    let mut pool: Vec<Card> = player.influences.clone();
    pool.extend(drawn.iter().cloned());
    let first = pool.iter().find(|card| card.id == card_ids[0]).cloned();
    let second = pool.iter().find(|card| card.id == card_ids[1]).cloned();
    let (Some(first), Some(second)) = (first, second) else {
        return ApplyResult::err(
            ErrorCode::InvalidReturnCards,
            "returned cards must come from the exchange pool",
        );
    };
    let keep: Vec<Card> = pool
        .into_iter()
        .filter(|card| card.id != card_ids[0] && card.id != card_ids[1])
        .collect();
    if keep.len() != player.influences.len() {
        return ApplyResult::err(
            ErrorCode::InvalidReturnCards,
            "exchange must keep the same influence count",
        );
    }
    let mut returned_deck = state.deck.clone();
    returned_deck.push(first);
    returned_deck.push(second);
    let deck = shuffle(&returned_deck, rng);
    let mut next_player = player.clone();
    next_player.influences = keep;
    let mut next = replace_player(state, next_player);
    next.deck = deck;
    next.phase = Phase::AwaitAction {
        actor: player_id.to_string(),
    };
    ApplyResult::ok(end_turn(&next))
}

pub fn apply(state: &GameState, player_id: &str, command: &Command, rng: &mut dyn Rng) -> ApplyResult {
    if matches!(state.phase, Phase::GameOver { .. }) {
        return ApplyResult::err(ErrorCode::GameOver, "the game is over");
    }
    if let Some(err) = require_living_actor(state, player_id) {
        return err;
    }
    match command {
        Command::Income => apply_action(state, player_id, Action::Income),
        Command::ForeignAid => apply_action(state, player_id, Action::ForeignAid),
        Command::Tax => apply_action(state, player_id, Action::Tax),
        Command::Exchange => apply_action(state, player_id, Action::Exchange),
        Command::Coup { target } => apply_action(
            state,
            player_id,
            Action::Coup {
                target: target.clone(),
            },
        ),
        Command::Assassinate { target } => apply_action(
            state,
            player_id,
            Action::Assassinate {
                target: target.clone(),
            },
        ),
        Command::Steal { target } => apply_action(
            state,
            player_id,
            Action::Steal {
                target: target.clone(),
            },
        ),
        Command::Pass => apply_pass(state, player_id),
        Command::Challenge => apply_challenge(state, player_id),
        Command::Block { role } => apply_block(state, player_id, *role),
        Command::Prove { influence_index } => apply_prove(state, player_id, *influence_index, rng),
        Command::Concede => apply_concede(state, player_id),
        Command::Reveal { influence_index } => apply_reveal(state, player_id, *influence_index),
        Command::ReturnCards { card_ids } => apply_return_cards(state, player_id, card_ids, rng),
    }
}

pub fn current_actor(state: &GameState) -> Option<&str> {
    if matches!(state.phase, Phase::GameOver { .. }) {
        None
    } else {
        Some(&state.actor)
    }
}
