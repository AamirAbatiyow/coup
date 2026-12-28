use crate::card::Card;
use crate::coins::Coins;
use crate::command::{Action, Command};
use crate::error::ApplyError;
use crate::ids::PlayerId;
use crate::phase::{ChallengeSource, Continuation, DraftState, Phase};
use crate::query::{
    action_cost, block_roles, claimed_role, eligible_blockers, is_blockable, living_opponents,
    must_coup,
};
use crate::rng::Rng;
use crate::role::{CourtRoles, Role};
use crate::setup::finish_draft;
use crate::state::GameState;

struct ActionChallengeWindow {
    actor: PlayerId,
    action: Action,
    claimed_role: Role,
    pending: Vec<PlayerId>,
    responded: Vec<PlayerId>,
}

struct BlockWindow {
    actor: PlayerId,
    action: Action,
    pending: Vec<PlayerId>,
    responded: Vec<PlayerId>,
}

struct BlockChallengeWindow {
    actor: PlayerId,
    action: Action,
    blocker: PlayerId,
    claimed_role: Role,
    pending: Vec<PlayerId>,
    responded: Vec<PlayerId>,
}

struct ProveWindow {
    claimant: PlayerId,
    challenger: PlayerId,
    claimed_role: Role,
    source: ChallengeSource,
    action: Action,
    actor: PlayerId,
}

pub fn apply(
    state: &GameState,
    player: PlayerId,
    command: Command,
    rng: &mut Rng,
) -> Result<GameState, ApplyError> {
    if matches!(state.phase, Phase::GameOver { .. }) {
        return Err(ApplyError::GameOver);
    }
    let mut next = state.clone();
    apply_in_place(&mut next, player, command, rng)?;
    settle(&mut next);
    Ok(next)
}

fn apply_in_place(
    state: &mut GameState,
    player: PlayerId,
    command: Command,
    rng: &mut Rng,
) -> Result<(), ApplyError> {
    require_player(state, player)?;
    match state.phase.clone() {
        Phase::Draft(draft) => apply_draft(state, player, command, draft, rng),
        Phase::AwaitAction { actor } => apply_action(state, player, command, actor, rng),
        Phase::AwaitActionChallenge {
            actor,
            action,
            claimed_role,
            pending,
            responded,
        } => apply_action_challenge(
            state,
            player,
            command,
            ActionChallengeWindow {
                actor,
                action,
                claimed_role,
                pending,
                responded,
            },
            rng,
        ),
        Phase::AwaitProve {
            claimant,
            challenger,
            claimed_role,
            source,
            action,
            actor,
        } => apply_prove(
            state,
            player,
            command,
            ProveWindow {
                claimant,
                challenger,
                claimed_role,
                source,
                action,
                actor,
            },
            rng,
        ),
        Phase::AwaitBlock {
            actor,
            action,
            pending,
            responded,
        } => apply_block(
            state,
            player,
            command,
            BlockWindow {
                actor,
                action,
                pending,
                responded,
            },
            rng,
        ),
        Phase::AwaitBlockChallenge {
            actor,
            action,
            blocker,
            claimed_role,
            pending,
            responded,
        } => apply_block_challenge(
            state,
            player,
            command,
            BlockChallengeWindow {
                actor,
                action,
                blocker,
                claimed_role,
                pending,
                responded,
            },
        ),
        Phase::AwaitLoseInfluence {
            actor,
            player: loser,
            then,
        } => apply_reveal(state, player, command, actor, loser, then, rng),
        Phase::AwaitAmbassadorExchange { actor, drawn } => {
            apply_return(state, player, command, actor, drawn, 2, rng)
        }
        Phase::AwaitInquisitorExchange { actor, drawn } => {
            apply_return(state, player, command, actor, vec![drawn], 1, rng)
        }
        Phase::AwaitExamineShow { actor, target } => {
            apply_examine_show(state, player, command, actor, target)
        }
        Phase::AwaitExamineDecision {
            actor,
            target,
            shown,
        } => apply_examine_decision(state, player, command, actor, target, shown, rng),
        Phase::GameOver { .. } => Err(ApplyError::GameOver),
    }
}

fn apply_draft(
    state: &mut GameState,
    player: PlayerId,
    command: Command,
    mut draft: DraftState,
    rng: &mut Rng,
) -> Result<(), ApplyError> {
    let Command::DraftPick { index } = command else {
        return Err(ApplyError::WrongPhase);
    };
    if player != draft.next {
        return Err(ApplyError::NotActor);
    }
    let set = draft
        .sets
        .get(player.index())
        .ok_or(ApplyError::UnknownPlayer)?;
    let card = set
        .get(index)
        .copied()
        .ok_or(ApplyError::InvalidDraftPick)?;
    if let Some(slot) = draft.picks.get_mut(player.index()) {
        *slot = Some(card);
    } else {
        return Err(ApplyError::UnknownPlayer);
    }
    if draft.picks.iter().all(Option::is_some) {
        state.phase = Phase::Draft(draft);
        finish_draft(state, rng).map_err(|_| ApplyError::InvalidDraftPick)?;
        return Ok(());
    }
    let next = state
        .next_living_after(player)
        .or_else(|| PlayerId::from_index((player.index() + 1) % state.players.len()))
        .ok_or(ApplyError::UnknownPlayer)?;
    draft.next = next;
    state.phase = Phase::Draft(draft);
    Ok(())
}

fn apply_action(
    state: &mut GameState,
    player: PlayerId,
    command: Command,
    actor: PlayerId,
    rng: &mut Rng,
) -> Result<(), ApplyError> {
    if player != actor {
        return Err(ApplyError::NotActor);
    }
    require_living(state, actor)?;
    let action = Action::from_command(&command).ok_or(ApplyError::WrongPhase)?;
    validate_action(state, actor, &action)?;
    pay_action_cost(state, actor, &action)?;

    match &action {
        Action::Income => {
            take_from_treasury(state, actor, Coins::new(1));
            end_turn(state, actor);
        }
        Action::Coup { target } => {
            lose_influence_or_continue(state, actor, *target, Continuation::EndTurn, rng);
        }
        Action::ForeignAid => open_block_or_resolve(state, actor, action, rng),
        Action::Tax
        | Action::Assassinate { .. }
        | Action::Steal { .. }
        | Action::Exchange
        | Action::InquisitorExchange
        | Action::Examine { .. } => {
            let role = claimed_role(state.config.court(), &action).ok_or(ApplyError::WrongPhase)?;
            open_challenge(state, actor, action, role, rng);
        }
    }
    Ok(())
}

fn validate_action(state: &GameState, actor: PlayerId, action: &Action) -> Result<(), ApplyError> {
    if must_coup(state, actor) && !matches!(action, Action::Coup { .. }) {
        return Err(ApplyError::MustCoup);
    }
    match action {
        Action::Exchange => {
            if state.config.court() != CourtRoles::Ambassador {
                return Err(ApplyError::ActionUnavailable);
            }
            if state.deck.len() < 2 {
                return Err(ApplyError::CourtTooSmall);
            }
        }
        Action::InquisitorExchange => {
            if state.config.court() != CourtRoles::Inquisitor {
                return Err(ApplyError::ActionUnavailable);
            }
            if state.deck.is_empty() {
                return Err(ApplyError::CourtTooSmall);
            }
        }
        Action::Examine { target } => {
            if state.config.court() != CourtRoles::Inquisitor {
                return Err(ApplyError::ActionUnavailable);
            }
            validate_target(state, actor, *target)?;
        }
        Action::Coup { target } | Action::Assassinate { target } | Action::Steal { target } => {
            validate_target(state, actor, *target)?;
        }
        Action::Income | Action::ForeignAid | Action::Tax => {}
    }
    let cost = action_cost(state, action);
    let coins = state
        .player(actor)
        .map(|p| p.coins)
        .ok_or(ApplyError::UnknownPlayer)?;
    if coins < cost {
        return Err(ApplyError::InsufficientCoins);
    }
    Ok(())
}

fn validate_target(state: &GameState, actor: PlayerId, target: PlayerId) -> Result<(), ApplyError> {
    if target == actor {
        return Err(ApplyError::CannotTargetSelf);
    }
    let player = state.player(target).ok_or(ApplyError::InvalidTarget)?;
    if !player.living() {
        return Err(ApplyError::InvalidTarget);
    }
    Ok(())
}

fn pay_action_cost(
    state: &mut GameState,
    actor: PlayerId,
    action: &Action,
) -> Result<(), ApplyError> {
    let cost = action_cost(state, action);
    if cost == Coins::ZERO {
        return Ok(());
    }
    let player = state.player_mut(actor).ok_or(ApplyError::UnknownPlayer)?;
    player.coins = player
        .coins
        .checked_sub(cost)
        .ok_or(ApplyError::InsufficientCoins)?;
    state.treasury = state.treasury.saturating_add(cost);
    Ok(())
}

fn refund_assassinate(state: &mut GameState, actor: PlayerId, action: &Action) {
    if matches!(action, Action::Assassinate { .. }) {
        let cost = Coins::new(3);
        if let Some(player) = state.player_mut(actor) {
            if player.living() {
                player.coins = player.coins.saturating_add(cost);
                state.treasury = state.treasury.checked_sub(cost).unwrap_or(Coins::ZERO);
            }
        }
    }
}

fn apply_action_challenge(
    state: &mut GameState,
    player: PlayerId,
    command: Command,
    mut window: ActionChallengeWindow,
    rng: &mut Rng,
) -> Result<(), ApplyError> {
    if player == window.actor {
        return Err(ApplyError::CannotChallengeSelf);
    }
    if window.responded.contains(&player) {
        return Err(ApplyError::AlreadyResponded);
    }
    if !window.pending.contains(&player) {
        return Err(ApplyError::NotYourResponse { player });
    }
    match command {
        Command::Pass => {
            window.pending.retain(|id| *id != player);
            window.responded.push(player);
            if window.pending.is_empty() {
                open_block_or_resolve(state, window.actor, window.action, rng);
            } else {
                state.phase = Phase::AwaitActionChallenge {
                    actor: window.actor,
                    action: window.action,
                    claimed_role: window.claimed_role,
                    pending: window.pending,
                    responded: window.responded,
                };
            }
            Ok(())
        }
        Command::Challenge => {
            state.phase = Phase::AwaitProve {
                claimant: window.actor,
                challenger: player,
                claimed_role: window.claimed_role,
                source: ChallengeSource::Action,
                action: window.action,
                actor: window.actor,
            };
            Ok(())
        }
        _ => Err(ApplyError::WrongPhase),
    }
}

fn apply_block(
    state: &mut GameState,
    player: PlayerId,
    command: Command,
    mut window: BlockWindow,
    rng: &mut Rng,
) -> Result<(), ApplyError> {
    if window.responded.contains(&player) {
        return Err(ApplyError::AlreadyResponded);
    }
    if !window.pending.contains(&player) {
        return Err(ApplyError::NotEligibleToBlock);
    }
    match command {
        Command::Pass => {
            window.pending.retain(|id| *id != player);
            window.responded.push(player);
            if window.pending.is_empty() {
                resolve_action(state, window.actor, window.action, rng);
            } else {
                state.phase = Phase::AwaitBlock {
                    actor: window.actor,
                    action: window.action,
                    pending: window.pending,
                    responded: window.responded,
                };
            }
            Ok(())
        }
        Command::Block { role } => {
            let legal = block_roles(state.config.court(), &window.action);
            if !legal.contains(&role) {
                return Err(ApplyError::InvalidBlockRole { role });
            }
            let challengers = living_opponents(state, player);
            if challengers.is_empty() {
                resolve_block_success(state, window.actor);
            } else {
                state.phase = Phase::AwaitBlockChallenge {
                    actor: window.actor,
                    action: window.action,
                    blocker: player,
                    claimed_role: role,
                    pending: challengers,
                    responded: Vec::new(),
                };
            }
            Ok(())
        }
        _ => Err(ApplyError::WrongPhase),
    }
}

fn apply_block_challenge(
    state: &mut GameState,
    player: PlayerId,
    command: Command,
    mut window: BlockChallengeWindow,
) -> Result<(), ApplyError> {
    if player == window.blocker {
        return Err(ApplyError::CannotChallengeSelf);
    }
    if window.responded.contains(&player) {
        return Err(ApplyError::AlreadyResponded);
    }
    if !window.pending.contains(&player) {
        return Err(ApplyError::NotYourResponse { player });
    }
    match command {
        Command::Pass => {
            window.pending.retain(|id| *id != player);
            window.responded.push(player);
            if window.pending.is_empty() {
                resolve_block_success(state, window.actor);
            } else {
                state.phase = Phase::AwaitBlockChallenge {
                    actor: window.actor,
                    action: window.action,
                    blocker: window.blocker,
                    claimed_role: window.claimed_role,
                    pending: window.pending,
                    responded: window.responded,
                };
            }
            Ok(())
        }
        Command::Challenge => {
            state.phase = Phase::AwaitProve {
                claimant: window.blocker,
                challenger: player,
                claimed_role: window.claimed_role,
                source: ChallengeSource::Block,
                action: window.action,
                actor: window.actor,
            };
            Ok(())
        }
        _ => Err(ApplyError::WrongPhase),
    }
}

fn apply_prove(
    state: &mut GameState,
    player: PlayerId,
    command: Command,
    window: ProveWindow,
    rng: &mut Rng,
) -> Result<(), ApplyError> {
    if player != window.claimant {
        return Err(ApplyError::NotActor);
    }
    match command {
        Command::Prove { influence_index } => {
            prove_claim(
                state,
                window.claimant,
                influence_index,
                window.claimed_role,
                rng,
            )?;
            lose_influence_or_continue(
                state,
                window.actor,
                window.challenger,
                match window.source {
                    ChallengeSource::Action => Continuation::OpenBlockOrResolve {
                        action: window.action,
                        actor: window.actor,
                    },
                    ChallengeSource::Block => Continuation::BlockSucceeded,
                },
                rng,
            );
            Ok(())
        }
        Command::Concede => {
            let then = match window.source {
                ChallengeSource::Action => Continuation::CancelAction {
                    action: window.action,
                    actor: window.actor,
                },
                ChallengeSource::Block => Continuation::AfterFailedBlockChallenge {
                    action: window.action,
                    actor: window.actor,
                },
            };
            lose_influence_or_continue(state, window.actor, window.claimant, then, rng);
            Ok(())
        }
        _ => Err(ApplyError::WrongPhase),
    }
}

fn prove_claim(
    state: &mut GameState,
    claimant: PlayerId,
    influence_index: usize,
    claimed_role: Role,
    rng: &mut Rng,
) -> Result<(), ApplyError> {
    let player = state
        .player_mut(claimant)
        .ok_or(ApplyError::UnknownPlayer)?;
    let card = player
        .influences
        .get(influence_index)
        .copied()
        .ok_or(ApplyError::InvalidInfluenceIndex)?;
    if card.role != claimed_role {
        return Err(ApplyError::CannotProve);
    }
    player.influences.remove(influence_index);
    state.deck.push(card);
    rng.shuffle(&mut state.deck);
    let drawn = state.deck.pop().ok_or(ApplyError::CourtTooSmall)?;
    let player = state
        .player_mut(claimant)
        .ok_or(ApplyError::UnknownPlayer)?;
    player.influences.push(drawn);
    Ok(())
}

fn apply_reveal(
    state: &mut GameState,
    player: PlayerId,
    command: Command,
    actor: PlayerId,
    loser: PlayerId,
    then: Continuation,
    rng: &mut Rng,
) -> Result<(), ApplyError> {
    if player != loser {
        return Err(ApplyError::NotActor);
    }
    let Command::Reveal { influence_index } = command else {
        return Err(ApplyError::WrongPhase);
    };
    reveal_card(state, loser, influence_index)?;
    continue_after(state, actor, then, rng);
    Ok(())
}

fn apply_return(
    state: &mut GameState,
    player: PlayerId,
    command: Command,
    actor: PlayerId,
    drawn: Vec<Card>,
    count: usize,
    rng: &mut Rng,
) -> Result<(), ApplyError> {
    if player != actor {
        return Err(ApplyError::NotActor);
    }
    let Command::ReturnCards { card_ids } = command else {
        return Err(ApplyError::WrongPhase);
    };
    if card_ids.len() != count {
        return Err(ApplyError::InvalidReturnCards);
    }
    let mut unique = card_ids.clone();
    unique.sort();
    unique.dedup();
    if unique.len() != count {
        return Err(ApplyError::InvalidReturnCards);
    }

    let mut pool = state
        .player(actor)
        .ok_or(ApplyError::UnknownPlayer)?
        .influences
        .clone();
    pool.extend(drawn.iter().copied());
    state.pending.clear();

    let mut kept = Vec::new();
    let mut returned = Vec::new();
    for card in pool {
        if card_ids.contains(&card.id) {
            returned.push(card);
        } else {
            kept.push(card);
        }
    }
    if returned.len() != count {
        return Err(ApplyError::InvalidReturnCards);
    }
    let expected_keep = state.player(actor).map(|p| p.influences.len()).unwrap_or(0);
    if kept.len() != expected_keep {
        return Err(ApplyError::InvalidReturnCards);
    }
    if let Some(p) = state.player_mut(actor) {
        p.influences = kept;
    }
    state.deck.extend(returned);
    rng.shuffle(&mut state.deck);
    end_turn(state, actor);
    Ok(())
}

fn apply_examine_show(
    state: &mut GameState,
    player: PlayerId,
    command: Command,
    actor: PlayerId,
    target: PlayerId,
) -> Result<(), ApplyError> {
    if player != target {
        return Err(ApplyError::NotActor);
    }
    let Command::ShowInfluence { influence_index } = command else {
        return Err(ApplyError::WrongPhase);
    };
    let shown = state
        .player(target)
        .and_then(|p| p.influences.get(influence_index).copied())
        .ok_or(ApplyError::InvalidInfluenceIndex)?;
    state.phase = Phase::AwaitExamineDecision {
        actor,
        target,
        shown,
    };
    Ok(())
}

fn apply_examine_decision(
    state: &mut GameState,
    player: PlayerId,
    command: Command,
    actor: PlayerId,
    target: PlayerId,
    shown: Card,
    rng: &mut Rng,
) -> Result<(), ApplyError> {
    if player != actor {
        return Err(ApplyError::NotActor);
    }
    match command {
        Command::ExamineKeep => {
            end_turn(state, actor);
            Ok(())
        }
        Command::ExamineForceSwap => {
            if state.deck.is_empty() {
                return Err(ApplyError::CourtTooSmall);
            }
            rng.shuffle(&mut state.deck);
            let drawn = state.deck.pop().ok_or(ApplyError::CourtTooSmall)?;
            let target_player = state.player_mut(target).ok_or(ApplyError::UnknownPlayer)?;
            let index = target_player
                .influences
                .iter()
                .position(|card| card.id == shown.id)
                .ok_or(ApplyError::InvalidInfluenceIndex)?;
            target_player.influences[index] = drawn;
            state.deck.push(shown);
            rng.shuffle(&mut state.deck);
            end_turn(state, actor);
            Ok(())
        }
        _ => Err(ApplyError::WrongPhase),
    }
}

fn open_challenge(
    state: &mut GameState,
    actor: PlayerId,
    action: Action,
    claimed_role: Role,
    rng: &mut Rng,
) {
    let pending = living_opponents(state, actor);
    if pending.is_empty() {
        open_block_or_resolve(state, actor, action, rng);
        return;
    }
    state.phase = Phase::AwaitActionChallenge {
        actor,
        action,
        claimed_role,
        pending,
        responded: Vec::new(),
    };
}

fn open_block_or_resolve(state: &mut GameState, actor: PlayerId, action: Action, rng: &mut Rng) {
    if is_blockable(&action) {
        let pending = eligible_blockers(state, actor, &action);
        if !pending.is_empty() {
            state.phase = Phase::AwaitBlock {
                actor,
                action,
                pending,
                responded: Vec::new(),
            };
            return;
        }
    }
    resolve_action(state, actor, action, rng);
}

fn resolve_block_success(state: &mut GameState, actor: PlayerId) {
    end_turn(state, actor);
}

fn resolve_action(state: &mut GameState, actor: PlayerId, action: Action, rng: &mut Rng) {
    match action {
        Action::Income => {
            take_from_treasury(state, actor, Coins::new(1));
            end_turn(state, actor);
        }
        Action::ForeignAid => {
            take_from_treasury(state, actor, Coins::new(2));
            end_turn(state, actor);
        }
        Action::Tax => {
            take_from_treasury(state, actor, Coins::new(3));
            end_turn(state, actor);
        }
        Action::Coup { target } => {
            lose_influence_or_continue(state, actor, target, Continuation::EndTurn, rng);
        }
        Action::Assassinate { target } => {
            if state.player(target).map(|p| p.living()).unwrap_or(false) {
                lose_influence_or_continue(state, actor, target, Continuation::EndTurn, rng);
            } else {
                end_turn(state, actor);
            }
        }
        Action::Steal { target } => {
            steal(state, actor, target);
            end_turn(state, actor);
        }
        Action::Exchange => begin_ambassador_exchange(state, actor, rng),
        Action::InquisitorExchange => begin_inquisitor_exchange(state, actor, rng),
        Action::Examine { target } => {
            if state.player(target).map(|p| p.living()).unwrap_or(false) {
                state.phase = Phase::AwaitExamineShow { actor, target };
            } else {
                end_turn(state, actor);
            }
        }
    }
}

fn begin_ambassador_exchange(state: &mut GameState, actor: PlayerId, rng: &mut Rng) {
    rng.shuffle(&mut state.deck);
    let mut drawn = Vec::new();
    for _ in 0..2 {
        if let Some(card) = state.deck.pop() {
            drawn.push(card);
        }
    }
    if drawn.len() < 2 {
        state.deck.extend(drawn);
        end_turn(state, actor);
        return;
    }
    state.pending = drawn.clone();
    state.phase = Phase::AwaitAmbassadorExchange { actor, drawn };
}

fn begin_inquisitor_exchange(state: &mut GameState, actor: PlayerId, rng: &mut Rng) {
    rng.shuffle(&mut state.deck);
    if let Some(drawn) = state.deck.pop() {
        state.pending = vec![drawn];
        state.phase = Phase::AwaitInquisitorExchange { actor, drawn };
    } else {
        end_turn(state, actor);
    }
}

fn steal(state: &mut GameState, actor: PlayerId, target: PlayerId) {
    let available = state.player(target).map(|p| p.coins).unwrap_or(Coins::ZERO);
    let take = available.min(Coins::new(2));
    if let Some(victim) = state.player_mut(target) {
        victim.coins = victim.coins.checked_sub(take).unwrap_or(Coins::ZERO);
    }
    if let Some(thief) = state.player_mut(actor) {
        thief.coins = thief.coins.saturating_add(take);
    }
}

fn take_from_treasury(state: &mut GameState, actor: PlayerId, amount: Coins) {
    let take = state.treasury.min(amount);
    state.treasury = state.treasury.checked_sub(take).unwrap_or(Coins::ZERO);
    if let Some(player) = state.player_mut(actor) {
        player.coins = player.coins.saturating_add(take);
    }
}

fn lose_influence_or_continue(
    state: &mut GameState,
    actor: PlayerId,
    loser: PlayerId,
    then: Continuation,
    rng: &mut Rng,
) {
    let Some(player) = state.player(loser) else {
        continue_after(state, actor, then, rng);
        return;
    };
    if !player.living() {
        continue_after(state, actor, then, rng);
        return;
    }
    if player.influences.len() == 1 {
        let _ = reveal_card(state, loser, 0);
        continue_after(state, actor, then, rng);
        return;
    }
    state.phase = Phase::AwaitLoseInfluence {
        actor,
        player: loser,
        then,
    };
}

fn reveal_card(
    state: &mut GameState,
    loser: PlayerId,
    influence_index: usize,
) -> Result<(), ApplyError> {
    let player = state.player_mut(loser).ok_or(ApplyError::UnknownPlayer)?;
    if influence_index >= player.influences.len() {
        return Err(ApplyError::InvalidInfluenceIndex);
    }
    let card = player.influences.remove(influence_index);
    player.revealed.push(card);
    if player.influences.is_empty() {
        let coins = player.coins;
        player.coins = Coins::ZERO;
        state.treasury = state.treasury.saturating_add(coins);
    }
    Ok(())
}

fn continue_after(state: &mut GameState, actor: PlayerId, then: Continuation, rng: &mut Rng) {
    if state.living_count() <= 1 {
        settle(state);
        return;
    }
    match then {
        Continuation::EndTurn => end_turn(state, actor),
        Continuation::OpenBlockOrResolve { action, actor } => {
            open_block_or_resolve(state, actor, action, rng)
        }
        Continuation::ResolveAction { action, actor } => resolve_action(state, actor, action, rng),
        Continuation::CancelAction { action, actor } => {
            refund_assassinate(state, actor, &action);
            end_turn(state, actor);
        }
        Continuation::BlockSucceeded => end_turn(state, actor),
        Continuation::AfterFailedBlockChallenge { action, actor } => {
            resolve_action(state, actor, action, rng)
        }
    }
}

fn end_turn(state: &mut GameState, actor: PlayerId) {
    if state.living_count() <= 1 {
        settle(state);
        return;
    }
    let next = state.next_living_after(actor);
    if let Some(next) = next {
        state.phase = Phase::AwaitAction { actor: next };
        state.turn = state.turn.saturating_add(1);
    } else {
        settle(state);
    }
}

fn settle(state: &mut GameState) {
    if let Phase::GameOver { .. } = state.phase {
        return;
    }
    let living = state.living_ids();
    if living.len() == 1 {
        if let Some(winner) = living.first().copied() {
            state.deck.append(&mut state.pending);
            state.phase = Phase::GameOver { winner };
        }
    }
}

fn require_player(state: &GameState, player: PlayerId) -> Result<(), ApplyError> {
    if state.player(player).is_none() {
        return Err(ApplyError::UnknownPlayer);
    }
    if matches!(
        state.phase,
        Phase::AwaitAction { .. } | Phase::Draft(_) | Phase::AwaitLoseInfluence { .. }
    ) {
        require_living(state, player)?;
    }
    Ok(())
}

fn require_living(state: &GameState, player: PlayerId) -> Result<(), ApplyError> {
    let p = state.player(player).ok_or(ApplyError::UnknownPlayer)?;
    if !p.living() {
        return Err(ApplyError::Eliminated);
    }
    Ok(())
}

/// Resolve a block window that has no remaining challengers. Used by timeout handling.
pub fn force_resolve_open_block(state: &mut GameState, rng: &mut Rng) {
    if let Phase::AwaitBlock {
        actor,
        action,
        pending,
        ..
    } = state.phase.clone()
    {
        if pending.is_empty() {
            resolve_action(state, actor, action, rng);
            settle(state);
        }
    }
}
