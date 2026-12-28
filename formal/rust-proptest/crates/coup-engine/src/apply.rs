use crate::query::{
    claimed_role_for_action, clone_state, get_player, is_blockable, legal_block_roles,
    living_players, next_living_actor, other_living_ids, replace_player, require_player,
};
#[cfg(not(feature = "mutant-skip-must-coup"))]
use coup_obs::MUST_COUP_COINS;
use coup_obs::{
    draw_cards, err, is_alive, shuffle, Action, ApplyResult, Card, ChallengeSource, Command,
    Continuation, ErrorCode, GameState, Phase, PlayerId, Rng, Role, ASSASSINATE_COST, COUP_COST,
};

fn error(code: ErrorCode, message: &str) -> ApplyResult {
    Err(err(code, message))
}

fn take_treasury(state: &GameState, amount: u32) -> (GameState, u32) {
    let taken = amount.min(state.treasury);
    let mut next = state.clone();
    next.treasury -= taken;
    (next, taken)
}

fn add_coins(state: &GameState, player_id: PlayerId, amount: u32) -> GameState {
    let mut player = require_player(state, player_id).clone();
    player.coins += amount;
    replace_player(state, player)
}

fn pay_to_treasury(state: &GameState, player_id: PlayerId, amount: u32) -> GameState {
    let mut player = require_player(state, player_id).clone();
    #[cfg(feature = "mutant-coin-underflow")]
    {
        player.coins = player.coins.wrapping_sub(amount);
    }
    #[cfg(not(feature = "mutant-coin-underflow"))]
    {
        player.coins -= amount;
    }
    let mut next = replace_player(state, player);
    next.treasury += amount;
    next
}

fn living_winner(state: &GameState) -> Option<PlayerId> {
    let living = living_players(state);
    if living.len() == 1 {
        Some(living[0].id)
    } else {
        None
    }
}

fn end_turn(state: GameState) -> GameState {
    if let Some(winner) = living_winner(&state) {
        let mut next = state;
        next.phase = Phase::GameOver { winner };
        return next;
    }
    if matches!(state.phase, Phase::GameOver { .. }) {
        return state;
    }
    let actor = next_living_actor(&state, state.actor);
    let mut next = state;
    next.actor = actor;
    next.turn += 1;
    next.phase = Phase::AwaitAction { actor };
    next
}

fn eliminate_if_dead(state: GameState, player_id: PlayerId) -> GameState {
    let player = require_player(&state, player_id);
    if !player.influences.is_empty() {
        return state;
    }
    if player.coins == 0 {
        return state;
    }
    let coins = player.coins;
    let mut next_player = player.clone();
    next_player.coins = 0;
    let mut next = replace_player(&state, next_player);
    next.treasury += coins;
    next
}

fn reveal_influence(state: GameState, player_id: PlayerId, influence_index: usize) -> GameState {
    let mut player = require_player(&state, player_id).clone();
    let card = player.influences.remove(influence_index);
    player.revealed.push(card);
    eliminate_if_dead(replace_player(&state, player), player_id)
}

fn lose_influence(state: GameState, player_id: PlayerId, then: Continuation) -> GameState {
    if let Some(winner) = living_winner(&state) {
        let mut next = state;
        next.phase = Phase::GameOver { winner };
        return next;
    }
    let Some(player) = get_player(&state, player_id) else {
        return run_continuation(state, then);
    };
    if player.influences.is_empty() {
        return run_continuation(state, then);
    }
    if player.influences.len() == 1 {
        let next = reveal_influence(state, player_id, 0);
        if let Some(winner) = living_winner(&next) {
            let mut done = next;
            done.phase = Phase::GameOver { winner };
            return done;
        }
        return run_continuation(next, then);
    }
    let mut next = state;
    next.phase = Phase::AwaitLoseInfluence {
        actor: next.actor,
        player: player_id,
        then,
    };
    next
}

fn prove_claim(
    state: GameState,
    claimant: PlayerId,
    influence_index: usize,
    rng: &mut Rng,
) -> GameState {
    let mut player = require_player(&state, claimant).clone();
    let card = player.influences.remove(influence_index);
    let mut court = state.deck.clone();
    court.push(card);
    let returned = shuffle(&court, rng);
    let (drawn, rest) = draw_cards(&returned, 1);
    player.influences.extend(drawn);
    let mut next = replace_player(&state, player);
    next.deck = rest;
    next
}

fn open_challenge_or_continue(state: GameState, actor: PlayerId, action: Action) -> GameState {
    let Some(claimed_role) = claimed_role_for_action(&action) else {
        return open_block_or_resolve(state, actor, action);
    };
    let pending = other_living_ids(&state, actor);
    if pending.is_empty() {
        return open_block_or_resolve(state, actor, action);
    }
    let mut next = state;
    next.phase = Phase::AwaitActionChallenge {
        actor,
        action,
        claimed_role,
        pending,
    };
    next
}

fn eligible_blockers(state: &GameState, actor: PlayerId, action: &Action) -> Vec<PlayerId> {
    match action {
        Action::ForeignAid => other_living_ids(state, actor),
        Action::Steal { target } | Action::Assassinate { target } => {
            if let Some(target_player) = get_player(state, *target) {
                if is_alive(target_player) {
                    return vec![*target];
                }
            }
            Vec::new()
        }
        _ => Vec::new(),
    }
}

fn open_block_or_resolve(state: GameState, actor: PlayerId, action: Action) -> GameState {
    if let Some(winner) = living_winner(&state) {
        let mut next = state;
        next.phase = Phase::GameOver { winner };
        return next;
    }
    if !is_blockable(action.kind()) {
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
    if let Some(winner) = living_winner(&state) {
        let mut next = state;
        next.phase = Phase::GameOver { winner };
        return next;
    }
    match action {
        Action::Income => {
            let (taken_state, taken) = take_treasury(&state, 1);
            end_turn(add_coins(&taken_state, actor, taken))
        }
        Action::ForeignAid => {
            let (taken_state, taken) = take_treasury(&state, 2);
            end_turn(add_coins(&taken_state, actor, taken))
        }
        Action::Tax => {
            let (taken_state, taken) = take_treasury(&state, 3);
            end_turn(add_coins(&taken_state, actor, taken))
        }
        Action::Coup { target } | Action::Assassinate { target } => {
            match get_player(&state, target) {
                Some(player) if is_alive(player) => {
                    lose_influence(state, target, Continuation::EndTurn)
                }
                _ => end_turn(state),
            }
        }
        Action::Steal { target } => {
            let thief = require_player(&state, actor).clone();
            let Some(target_player) = get_player(&state, target) else {
                return end_turn(state);
            };
            if !is_alive(target_player) {
                return end_turn(state);
            }
            #[cfg(feature = "mutant-coin-underflow")]
            let amount = 2;
            #[cfg(not(feature = "mutant-coin-underflow"))]
            let amount = target_player.coins.min(2);

            let mut victim = target_player.clone();
            #[cfg(feature = "mutant-coin-underflow")]
            {
                victim.coins = victim.coins.wrapping_sub(amount);
            }
            #[cfg(not(feature = "mutant-coin-underflow"))]
            {
                victim.coins -= amount;
            }
            let after_target = replace_player(&state, victim);
            let mut thief = thief;
            thief.coins += amount;
            end_turn(replace_player(&after_target, thief))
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
    next.treasury = next.treasury.saturating_sub(ASSASSINATE_COST);
    next
}

fn cancel_action(state: GameState, actor: PlayerId, action: Action) -> GameState {
    end_turn(refund_assassinate(state, actor, &action))
}

fn run_continuation(state: GameState, then: Continuation) -> GameState {
    if let Some(winner) = living_winner(&state) {
        let mut next = state;
        next.phase = Phase::GameOver { winner };
        return next;
    }
    match then {
        Continuation::EndTurn => end_turn(state),
        Continuation::OpenBlockOrResolve { action, actor } => {
            open_block_or_resolve(state, actor, action)
        }
        Continuation::ResolveAction { action, actor } => resolve_action(state, actor, action),
        Continuation::CancelAction { action, actor } => cancel_action(state, actor, action),
        Continuation::BlockSucceeded => {
            #[cfg(feature = "mutant-contessa-refund")]
            {
                // MUTANT: refund the assassination fee when a Contessa block stands.
                if let Phase::AwaitLoseInfluence { .. } | Phase::AwaitAction { .. } = &state.phase {
                    // phase may already have moved; refund from the stored actor below
                }
            }
            end_turn(state)
        }
        Continuation::AfterFailedBlockChallenge { action, actor } => {
            resolve_action(state, actor, action)
        }
    }
}

fn require_living_actor(state: &GameState, player_id: PlayerId) -> Option<ApplyResult> {
    match get_player(state, player_id) {
        None => Some(error(
            ErrorCode::UnknownPlayer,
            "player is not in this game",
        )),
        Some(player) if !is_alive(player) => Some(error(
            ErrorCode::Eliminated,
            "eliminated players cannot act",
        )),
        Some(_) => None,
    }
}

fn target_error(state: &GameState, actor: PlayerId, target: PlayerId) -> Option<ApplyResult> {
    if target == actor {
        return Some(error(ErrorCode::CannotTargetSelf, "cannot target yourself"));
    }
    match get_player(state, target) {
        None => Some(error(
            ErrorCode::InvalidTarget,
            "target is not in this game",
        )),
        Some(player) if !is_alive(player) => Some(error(
            ErrorCode::InvalidTarget,
            "cannot target an eliminated player",
        )),
        Some(_) => None,
    }
}

fn apply_action(state: GameState, player_id: PlayerId, command: Action) -> ApplyResult {
    match &state.phase {
        Phase::AwaitAction { .. } => {}
        _ => {
            return error(
                ErrorCode::WrongPhase,
                "an action can only start on your turn",
            )
        }
    }
    if let Phase::AwaitAction { actor } = state.phase {
        if actor != player_id {
            return error(ErrorCode::NotActor, "only the current player may act");
        }
    }
    let actor = require_player(&state, player_id);
    #[cfg(not(feature = "mutant-skip-must-coup"))]
    {
        if actor.coins >= MUST_COUP_COINS && !matches!(command, Action::Coup { .. }) {
            return error(
                ErrorCode::MustCoup,
                "a player with 10 or more coins must Coup",
            );
        }
    }
    if matches!(
        command,
        Action::Coup { .. } | Action::Assassinate { .. } | Action::Steal { .. }
    ) {
        if let Some(bad) = target_error(&state, player_id, command.target().unwrap()) {
            return bad;
        }
    }
    #[cfg(not(feature = "mutant-coin-underflow"))]
    {
        if matches!(command, Action::Coup { .. }) && actor.coins < COUP_COST {
            return error(ErrorCode::InsufficientCoins, "Coup costs 7 coins");
        }
        if matches!(command, Action::Assassinate { .. }) && actor.coins < ASSASSINATE_COST {
            return error(ErrorCode::InsufficientCoins, "Assassinate costs 3 coins");
        }
    }

    match command {
        Action::Coup { .. } => {
            let next = pay_to_treasury(&state, player_id, COUP_COST);
            Ok(resolve_action(next, player_id, command))
        }
        Action::Assassinate { .. } => {
            let next = pay_to_treasury(&state, player_id, ASSASSINATE_COST);
            Ok(open_challenge_or_continue(next, player_id, command))
        }
        Action::Income => Ok(resolve_action(state, player_id, command)),
        Action::ForeignAid => Ok(open_block_or_resolve(state, player_id, command)),
        Action::Tax | Action::Steal { .. } | Action::Exchange => {
            Ok(open_challenge_or_continue(state, player_id, command))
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
                return error(
                    ErrorCode::CannotChallengeSelf,
                    "the actor cannot pass their own claim window",
                );
            }
            if !pending.contains(&player_id) {
                return error(
                    ErrorCode::AlreadyResponded,
                    "player has already responded or cannot respond",
                );
            }
            let next_pending = remove_pending(pending, player_id);
            if !next_pending.is_empty() {
                let mut next = state;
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
                return error(
                    ErrorCode::AlreadyResponded,
                    "player has already responded or cannot block",
                );
            }
            let next_pending = remove_pending(pending, player_id);
            if !next_pending.is_empty() {
                let mut next = state;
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
                return error(
                    ErrorCode::CannotChallengeSelf,
                    "the blocker cannot pass their own claim window",
                );
            }
            if !pending.contains(&player_id) {
                return error(
                    ErrorCode::AlreadyResponded,
                    "player has already responded or cannot respond",
                );
            }
            let next_pending = remove_pending(pending, player_id);
            if !next_pending.is_empty() {
                let mut next = state;
                if let Phase::AwaitBlockChallenge { pending, .. } = &mut next.phase {
                    *pending = next_pending;
                }
                Ok(next)
            } else {
                // Successful unchallenged block: action cancelled, coins stay spent.
                #[cfg(feature = "mutant-contessa-refund")]
                {
                    if let Phase::AwaitBlockChallenge { action, actor, .. } = &phase {
                        if matches!(action, Action::Assassinate { .. }) {
                            let refunded = refund_assassinate(state.clone(), *actor, action);
                            return Ok(end_turn(refunded));
                        }
                    }
                }
                Ok(end_turn(state))
            }
        }
        _ => error(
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
                return error(
                    ErrorCode::CannotChallengeSelf,
                    "the actor cannot challenge their own claim",
                );
            }
            if !pending.contains(&player_id) {
                return error(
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
                return error(
                    ErrorCode::CannotChallengeSelf,
                    "the blocker cannot challenge their own claim",
                );
            }
            if !pending.contains(&player_id) {
                return error(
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
        _ => error(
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
        return error(
            ErrorCode::WrongPhase,
            "block is only legal in a block window",
        );
    };
    if !pending.contains(&player_id) {
        return error(
            ErrorCode::NotEligibleToBlock,
            "player cannot block this action",
        );
    }
    if !legal_block_roles(action.kind()).contains(&role) {
        return error(
            ErrorCode::InvalidBlockRole,
            "that role cannot block this action",
        );
    }
    let pending_after = other_living_ids(&state, player_id);
    if pending_after.is_empty() {
        #[cfg(feature = "mutant-contessa-refund")]
        {
            if matches!(action, Action::Assassinate { .. }) {
                let refunded = refund_assassinate(state.clone(), *actor, action);
                return Ok(end_turn(refunded));
            }
        }
        return Ok(end_turn(state));
    }
    let mut next = state;
    next.phase = Phase::AwaitBlockChallenge {
        actor: *actor,
        action: action.clone(),
        blocker: player_id,
        claimed_role: role,
        pending: pending_after,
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
        return error(
            ErrorCode::WrongPhase,
            "prove is only legal after a challenge",
        );
    };
    if claimant != player_id {
        return error(ErrorCode::NotActor, "only the challenged player may prove");
    }
    let player = require_player(&state, player_id);
    let Some(card) = player.influences.get(influence_index) else {
        return error(
            ErrorCode::InvalidInfluenceIndex,
            "influence index is out of range",
        );
    };
    if card.role != claimed_role {
        return error(
            ErrorCode::CannotProve,
            "that card does not match the claimed role",
        );
    }
    let proved = prove_claim(state, player_id, influence_index, rng);
    let assassinate_block =
        matches!(source, ChallengeSource::Block) && matches!(action, Action::Assassinate { .. });
    let then = match source {
        ChallengeSource::Action => Continuation::OpenBlockOrResolve {
            action: action.clone(),
            actor,
        },
        ChallengeSource::Block => Continuation::BlockSucceeded,
    };
    #[cfg(feature = "mutant-contessa-refund")]
    {
        if assassinate_block {
            let refunded = refund_assassinate(proved, actor, &action);
            return Ok(lose_influence(refunded, challenger, then));
        }
    }
    let _ = assassinate_block;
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
        return error(
            ErrorCode::WrongPhase,
            "concede is only legal after a challenge",
        );
    };
    if claimant != player_id {
        return error(
            ErrorCode::NotActor,
            "only the challenged player may concede",
        );
    }
    if matches!(source, ChallengeSource::Action) {
        let refunded = refund_assassinate(state, actor, &action);
        return Ok(lose_influence(refunded, claimant, Continuation::EndTurn));
    }
    Ok(lose_influence(
        state,
        claimant,
        Continuation::AfterFailedBlockChallenge { action, actor },
    ))
}

fn apply_reveal(state: GameState, player_id: PlayerId, influence_index: usize) -> ApplyResult {
    let Phase::AwaitLoseInfluence { player, then, .. } = state.phase.clone() else {
        return error(
            ErrorCode::WrongPhase,
            "reveal is only legal when losing influence",
        );
    };
    if player != player_id {
        return error(ErrorCode::NotActor, "only the losing player may reveal");
    }
    let found = require_player(&state, player_id);
    if found.influences.get(influence_index).is_none() {
        return error(
            ErrorCode::InvalidInfluenceIndex,
            "influence index is out of range",
        );
    }
    let next = reveal_influence(state, player_id, influence_index);
    Ok(run_continuation(next, then))
}

fn apply_return_cards(
    state: GameState,
    player_id: PlayerId,
    card_ids: [u8; 2],
    rng: &mut Rng,
) -> ApplyResult {
    let Phase::AwaitExchange { actor, drawn } = state.phase.clone() else {
        return error(
            ErrorCode::WrongPhase,
            "returnCards is only legal during Exchange",
        );
    };
    if actor != player_id {
        return error(
            ErrorCode::NotActor,
            "only the exchanging player may return cards",
        );
    }
    if card_ids[0] == card_ids[1] {
        return error(
            ErrorCode::InvalidReturnCards,
            "must return two distinct cards",
        );
    }
    let player = require_player(&state, player_id).clone();
    let mut pool: Vec<Card> = player.influences.clone();
    pool.extend(drawn);
    let first = pool.iter().find(|card| card.id == card_ids[0]).copied();
    let second = pool.iter().find(|card| card.id == card_ids[1]).copied();
    let (Some(first), Some(second)) = (first, second) else {
        return error(
            ErrorCode::InvalidReturnCards,
            "returned cards must come from the exchange pool",
        );
    };
    let keep: Vec<Card> = pool
        .into_iter()
        .filter(|card| card.id != card_ids[0] && card.id != card_ids[1])
        .collect();
    if keep.len() != player.influences.len() {
        return error(
            ErrorCode::InvalidReturnCards,
            "exchange must keep the same influence count",
        );
    }
    let mut court = state.deck.clone();
    court.push(first);
    court.push(second);
    let deck = shuffle(&court, rng);
    let mut next_player = player;
    next_player.influences = keep;
    let mut next = replace_player(&state, next_player);
    next.deck = deck;
    next.phase = Phase::AwaitAction { actor: player_id };
    Ok(end_turn(next))
}

pub fn apply(
    state: &GameState,
    player_id: PlayerId,
    command: &Command,
    rng: &mut Rng,
) -> ApplyResult {
    let snapshot = clone_state(state);
    if matches!(snapshot.phase, Phase::GameOver { .. }) {
        return error(ErrorCode::GameOver, "the game is over");
    }
    if let Some(living_error) = require_living_actor(&snapshot, player_id) {
        return living_error;
    }
    match command {
        Command::Income | Command::ForeignAid | Command::Tax | Command::Exchange => {
            apply_action(snapshot, player_id, command.as_action().unwrap())
        }
        Command::Coup { .. } | Command::Assassinate { .. } | Command::Steal { .. } => {
            apply_action(snapshot, player_id, command.as_action().unwrap())
        }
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

pub fn current_actor(state: &GameState) -> Option<PlayerId> {
    if matches!(state.phase, Phase::GameOver { .. }) {
        None
    } else {
        Some(state.actor)
    }
}
