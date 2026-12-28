//! Rules engine: legal moves and zero-allocation transitions on [`Work`].

use crate::types::*;
use crate::work::{legal_block_roles, Work};

fn living_winner(work: &Work) -> Option<u8> {
    if work.living_count() == 1 {
        for p in 0..work.n {
            if work.is_alive(p) {
                return Some(p);
            }
        }
    }
    None
}

fn end_turn(work: &mut Work) {
    if let Some(winner) = living_winner(work) {
        work.phase = Phase::GameOver;
        work.winner = winner;
        work.pending = 0;
        work.exch_n = 0;
        return;
    }
    if work.phase == Phase::GameOver {
        return;
    }
    let next = work.next_living(work.actor);
    work.actor = next;
    work.current = next;
    work.phase = Phase::AwaitAction;
    work.pending = 0;
    work.exch_n = 0;
    work.paid = false;
    work.target = NO_PLAYER;
    work.claimant = NO_PLAYER;
    work.challenger = NO_PLAYER;
    work.blocker = NO_PLAYER;
}

fn lose_influence(work: &mut Work, player: u8, then: Continuation) {
    if let Some(winner) = living_winner(work) {
        work.phase = Phase::GameOver;
        work.winner = winner;
        return;
    }
    if player >= work.n || work.live_n(player) == 0 {
        run_continuation(work, then);
        return;
    }
    if work.live_n(player) == 1 {
        let index = if work.live[player as usize][0] != 0 {
            0
        } else {
            1
        };
        let _ = work.reveal_influence(player, index);
        if let Some(winner) = living_winner(work) {
            work.phase = Phase::GameOver;
            work.winner = winner;
            return;
        }
        run_continuation(work, then);
        return;
    }
    work.phase = Phase::AwaitLoseInfluence;
    work.lose_player = player;
    work.cont = then;
    work.current = player;
    work.pending = 0;
}

fn open_block_or_resolve(work: &mut Work) {
    if let Some(winner) = living_winner(work) {
        work.phase = Phase::GameOver;
        work.winner = winner;
        return;
    }
    if !work.action.is_blockable() {
        resolve_action(work);
        return;
    }
    let pending = eligible_blockers(work);
    if pending == 0 {
        resolve_action(work);
        return;
    }
    work.phase = Phase::AwaitBlock;
    work.pending = pending;
    work.current = first_pending(pending);
}

fn eligible_blockers(work: &Work) -> u8 {
    match work.action {
        ActionKind::ForeignAid => work.living_mask() & !(1 << work.actor),
        ActionKind::Steal | ActionKind::Assassinate => {
            if work.target < work.n && work.is_alive(work.target) {
                1 << work.target
            } else {
                0
            }
        }
        _ => 0,
    }
}

fn open_challenge_or_continue(work: &mut Work) {
    if work.action.claimed_role().is_none() {
        open_block_or_resolve(work);
        return;
    }
    let pending = work.living_mask() & !(1 << work.actor);
    if pending == 0 {
        open_block_or_resolve(work);
        return;
    }
    work.phase = Phase::AwaitActionChallenge;
    work.claimant = work.actor;
    work.claim_role = work.action.claimed_role().unwrap().packed();
    work.claim_source = ClaimSource::Action;
    work.pending = pending;
    work.current = first_pending(pending);
}

fn resolve_action(work: &mut Work) {
    if let Some(winner) = living_winner(work) {
        work.phase = Phase::GameOver;
        work.winner = winner;
        return;
    }
    match work.action {
        ActionKind::Income => {
            let taken = work.take_treasury(1);
            work.add_coins(work.actor, taken);
            end_turn(work);
        }
        ActionKind::ForeignAid => {
            let taken = work.take_treasury(2);
            work.add_coins(work.actor, taken);
            end_turn(work);
        }
        ActionKind::Tax => {
            let taken = work.take_treasury(3);
            work.add_coins(work.actor, taken);
            end_turn(work);
        }
        ActionKind::Coup | ActionKind::Assassinate => {
            if work.target >= work.n || !work.is_alive(work.target) {
                end_turn(work);
                return;
            }
            lose_influence(work, work.target, Continuation::EndTurn);
        }
        ActionKind::Steal => {
            if work.target >= work.n || !work.is_alive(work.target) {
                end_turn(work);
                return;
            }
            let amount = work.coins[work.target as usize].min(2);
            work.coins[work.target as usize] -= amount;
            work.add_coins(work.actor, amount);
            end_turn(work);
        }
        ActionKind::Exchange => {
            if work.court_n < 2 {
                end_turn(work);
                return;
            }
            work.exch[0] = work.draw_court();
            work.exch[1] = work.draw_court();
            work.exch_n = 2;
            work.phase = Phase::AwaitExchange;
            work.current = work.actor;
            work.pending = 0;
        }
    }
}

fn refund_assassinate(work: &mut Work) {
    if work.action != ActionKind::Assassinate || !work.paid {
        return;
    }
    work.add_coins(work.actor, ASSASSINATE_COST);
    work.treasury = work.treasury.saturating_sub(ASSASSINATE_COST);
    work.paid = false;
}

fn cancel_action(work: &mut Work) {
    refund_assassinate(work);
    end_turn(work);
}

fn run_continuation(work: &mut Work, then: Continuation) {
    if let Some(winner) = living_winner(work) {
        work.phase = Phase::GameOver;
        work.winner = winner;
        return;
    }
    match then {
        Continuation::EndTurn => end_turn(work),
        Continuation::OpenBlockOrResolve => open_block_or_resolve(work),
        Continuation::ResolveAction => resolve_action(work),
        Continuation::CancelAction => cancel_action(work),
        Continuation::BlockSucceeded => end_turn(work),
        Continuation::AfterFailedBlockChallenge => resolve_action(work),
    }
}

fn first_pending(mask: u8) -> u8 {
    mask.trailing_zeros() as u8
}

fn require_living(work: &Work, player: u8) -> Result<(), ApplyError> {
    if player >= work.n {
        return Err(ApplyError::UnknownPlayer);
    }
    if !work.is_alive(player) {
        return Err(ApplyError::Eliminated);
    }
    Ok(())
}

fn target_error(work: &Work, actor: u8, target: u8) -> Result<(), ApplyError> {
    if target == actor {
        return Err(ApplyError::CannotTargetSelf);
    }
    if target >= work.n {
        return Err(ApplyError::InvalidTarget);
    }
    if !work.is_alive(target) {
        return Err(ApplyError::InvalidTarget);
    }
    Ok(())
}

fn apply_action(work: &mut Work, mv: Move) -> Result<(), ApplyError> {
    if work.phase != Phase::AwaitAction {
        return Err(ApplyError::WrongPhase);
    }
    if work.actor != mv.player {
        return Err(ApplyError::NotActor);
    }
    let action = match mv.kind {
        MoveKind::Income => ActionKind::Income,
        MoveKind::ForeignAid => ActionKind::ForeignAid,
        MoveKind::Coup => ActionKind::Coup,
        MoveKind::Tax => ActionKind::Tax,
        MoveKind::Assassinate => ActionKind::Assassinate,
        MoveKind::Steal => ActionKind::Steal,
        MoveKind::Exchange => ActionKind::Exchange,
        _ => return Err(ApplyError::WrongPhase),
    };
    if work.coins[mv.player as usize] >= MUST_COUP_COINS && action != ActionKind::Coup {
        return Err(ApplyError::MustCoup);
    }
    if action.needs_target() {
        target_error(work, mv.player, mv.a)?;
    }
    if action == ActionKind::Coup && work.coins[mv.player as usize] < COUP_COST {
        return Err(ApplyError::InsufficientCoins);
    }
    if action == ActionKind::Assassinate && work.coins[mv.player as usize] < ASSASSINATE_COST {
        return Err(ApplyError::InsufficientCoins);
    }

    work.action = action;
    work.target = if action.needs_target() {
        mv.a
    } else {
        NO_PLAYER
    };

    match action {
        ActionKind::Coup => {
            work.pay_to_treasury(mv.player, COUP_COST);
            resolve_action(work);
        }
        ActionKind::Assassinate => {
            work.pay_to_treasury(mv.player, ASSASSINATE_COST);
            work.paid = true;
            open_challenge_or_continue(work);
        }
        ActionKind::Income => resolve_action(work),
        ActionKind::ForeignAid => open_block_or_resolve(work),
        _ => open_challenge_or_continue(work),
    }
    Ok(())
}

fn apply_pass(work: &mut Work, player: u8) -> Result<(), ApplyError> {
    match work.phase {
        Phase::AwaitActionChallenge => {
            if work.actor == player {
                return Err(ApplyError::CannotChallengeSelf);
            }
            if work.pending & (1 << player) == 0 {
                return Err(ApplyError::AlreadyResponded);
            }
            work.pending &= !(1 << player);
            if work.pending != 0 {
                work.current = first_pending(work.pending);
                return Ok(());
            }
            open_block_or_resolve(work);
            Ok(())
        }
        Phase::AwaitBlock => {
            if work.pending & (1 << player) == 0 {
                return Err(ApplyError::AlreadyResponded);
            }
            work.pending &= !(1 << player);
            if work.pending != 0 {
                work.current = first_pending(work.pending);
                return Ok(());
            }
            resolve_action(work);
            Ok(())
        }
        Phase::AwaitBlockChallenge => {
            if work.blocker == player {
                return Err(ApplyError::CannotChallengeSelf);
            }
            if work.pending & (1 << player) == 0 {
                return Err(ApplyError::AlreadyResponded);
            }
            work.pending &= !(1 << player);
            if work.pending != 0 {
                work.current = first_pending(work.pending);
                return Ok(());
            }
            end_turn(work);
            Ok(())
        }
        _ => Err(ApplyError::WrongPhase),
    }
}

fn apply_challenge(work: &mut Work, player: u8) -> Result<(), ApplyError> {
    match work.phase {
        Phase::AwaitActionChallenge => {
            if work.actor == player {
                return Err(ApplyError::CannotChallengeSelf);
            }
            if work.pending & (1 << player) == 0 {
                return Err(ApplyError::AlreadyResponded);
            }
            work.phase = Phase::AwaitProve;
            work.claimant = work.actor;
            work.challenger = player;
            work.claim_source = ClaimSource::Action;
            work.claim_role = work.action.claimed_role().unwrap_or(Role::Duke).packed();
            work.pending = 0;
            work.current = work.claimant;
            Ok(())
        }
        Phase::AwaitBlockChallenge => {
            if work.blocker == player {
                return Err(ApplyError::CannotChallengeSelf);
            }
            if work.pending & (1 << player) == 0 {
                return Err(ApplyError::AlreadyResponded);
            }
            work.phase = Phase::AwaitProve;
            work.claimant = work.blocker;
            work.challenger = player;
            work.claim_source = ClaimSource::Block;
            work.claim_role = work.block_role;
            work.pending = 0;
            work.current = work.claimant;
            Ok(())
        }
        _ => Err(ApplyError::WrongPhase),
    }
}

fn apply_block(work: &mut Work, player: u8, role_packed: u8) -> Result<(), ApplyError> {
    if work.phase != Phase::AwaitBlock {
        return Err(ApplyError::WrongPhase);
    }
    if work.pending & (1 << player) == 0 {
        return Err(ApplyError::NotEligibleToBlock);
    }
    let allowed = legal_block_roles(work.action);
    if role_packed != allowed[0] && role_packed != allowed[1] {
        return Err(ApplyError::InvalidBlockRole);
    }
    if Role::from_packed(role_packed).is_none() {
        return Err(ApplyError::InvalidBlockRole);
    }
    work.blocker = player;
    work.block_role = role_packed;
    work.claimant = player;
    work.claim_role = role_packed;
    work.claim_source = ClaimSource::Block;
    let pending = work.living_mask() & !(1 << player);
    if pending == 0 {
        end_turn(work);
        return Ok(());
    }
    work.phase = Phase::AwaitBlockChallenge;
    work.pending = pending;
    work.current = first_pending(pending);
    Ok(())
}

fn apply_prove(work: &mut Work, player: u8, index: u8) -> Result<(), ApplyError> {
    if work.phase != Phase::AwaitProve {
        return Err(ApplyError::WrongPhase);
    }
    if work.claimant != player {
        return Err(ApplyError::NotActor);
    }
    if index >= 2 || work.live[player as usize][index as usize] == 0 {
        return Err(ApplyError::InvalidIndex);
    }
    if work.live[player as usize][index as usize] != work.claim_role {
        return Err(ApplyError::CannotProve);
    }
    let card = work.live[player as usize][index as usize];
    work.live[player as usize][index as usize] = 0;
    work.compact_live(player);
    work.return_to_court_and_shuffle(card);
    let drawn = work.draw_court();
    work.give_live(player, drawn);
    let then = if work.claim_source == ClaimSource::Action {
        Continuation::OpenBlockOrResolve
    } else {
        Continuation::BlockSucceeded
    };
    lose_influence(work, work.challenger, then);
    Ok(())
}

fn apply_concede(work: &mut Work, player: u8) -> Result<(), ApplyError> {
    if work.phase != Phase::AwaitProve {
        return Err(ApplyError::WrongPhase);
    }
    if work.claimant != player {
        return Err(ApplyError::NotActor);
    }
    if work.claim_source == ClaimSource::Action {
        refund_assassinate(work);
        lose_influence(work, work.claimant, Continuation::EndTurn);
    } else {
        lose_influence(work, work.claimant, Continuation::AfterFailedBlockChallenge);
    }
    Ok(())
}

fn apply_reveal(work: &mut Work, player: u8, index: u8) -> Result<(), ApplyError> {
    if work.phase != Phase::AwaitLoseInfluence {
        return Err(ApplyError::WrongPhase);
    }
    if work.lose_player != player {
        return Err(ApplyError::NotActor);
    }
    work.reveal_influence(player, index)?;
    run_continuation(work, work.cont);
    Ok(())
}

fn apply_return_cards(work: &mut Work, player: u8, i: u8, j: u8) -> Result<(), ApplyError> {
    if work.phase != Phase::AwaitExchange {
        return Err(ApplyError::WrongPhase);
    }
    if work.actor != player {
        return Err(ApplyError::NotActor);
    }
    if i == j {
        return Err(ApplyError::InvalidReturnCards);
    }
    let (pool, n) = work.exchange_pool(player);
    if i >= n || j >= n {
        return Err(ApplyError::InvalidReturnCards);
    }
    let keep_n = work.live_n(player);
    if n - 2 != keep_n {
        return Err(ApplyError::InvalidReturnCards);
    }
    let mut keep = [0u8; 2];
    let mut k = 0usize;
    for idx in 0..n {
        if idx != i && idx != j {
            if k >= 2 {
                return Err(ApplyError::InvalidReturnCards);
            }
            keep[k] = pool[idx as usize];
            k += 1;
        }
    }
    if k as u8 != keep_n {
        return Err(ApplyError::InvalidReturnCards);
    }
    let n_court = work.court_n as usize;
    work.court[n_court] = pool[i as usize];
    work.court[n_court + 1] = pool[j as usize];
    work.court_n += 2;
    crate::rng::shuffle(&mut work.court, work.court_n, &mut work.rng);
    work.live[player as usize] = keep;
    work.exch = [0; 4];
    work.exch_n = 0;
    end_turn(work);
    Ok(())
}

/// Apply one command to a working state.
pub fn apply_work(work: &mut Work, mv: Move) -> Result<(), ApplyError> {
    if work.phase == Phase::GameOver {
        return Err(ApplyError::GameOver);
    }
    require_living(work, mv.player)?;
    match mv.kind {
        MoveKind::Income
        | MoveKind::ForeignAid
        | MoveKind::Coup
        | MoveKind::Tax
        | MoveKind::Assassinate
        | MoveKind::Steal
        | MoveKind::Exchange => apply_action(work, mv),
        MoveKind::Pass => apply_pass(work, mv.player),
        MoveKind::Challenge => apply_challenge(work, mv.player),
        MoveKind::Block => apply_block(work, mv.player, mv.a),
        MoveKind::Prove => apply_prove(work, mv.player, mv.a),
        MoveKind::Concede => apply_concede(work, mv.player),
        MoveKind::Reveal => apply_reveal(work, mv.player, mv.a),
        MoveKind::ReturnCards => apply_return_cards(work, mv.player, mv.a, mv.b),
    }
}

fn action_moves(work: &Work, actor: u8, out: &mut MoveList) {
    if !work.is_alive(actor) {
        return;
    }
    let coins = work.coins[actor as usize];
    if coins >= COUP_COST {
        for t in 0..work.n {
            if t != actor && work.is_alive(t) {
                out.push(Move::coup(actor, t));
            }
        }
    }
    if coins >= MUST_COUP_COINS {
        return;
    }
    out.push(Move::income(actor));
    out.push(Move::foreign_aid(actor));
    out.push(Move::tax(actor));
    out.push(Move::exchange(actor));
    if coins >= ASSASSINATE_COST {
        for t in 0..work.n {
            if t != actor && work.is_alive(t) {
                out.push(Move::assassinate(actor, t));
            }
        }
    }
    for t in 0..work.n {
        if t != actor && work.is_alive(t) {
            out.push(Move::steal(actor, t));
        }
    }
}

/// Enumerate legal moves into a stack buffer.
pub fn legal_moves_work(work: &Work) -> MoveList {
    let mut out = MoveList::new();
    match work.phase {
        Phase::GameOver => {}
        Phase::AwaitAction => action_moves(work, work.actor, &mut out),
        Phase::AwaitActionChallenge | Phase::AwaitBlockChallenge => {
            for p in 0..work.n {
                if work.pending & (1 << p) != 0 {
                    out.push(Move::challenge(p));
                    out.push(Move::pass(p));
                }
            }
        }
        Phase::AwaitBlock => {
            let roles = legal_block_roles(work.action);
            for p in 0..work.n {
                if work.pending & (1 << p) != 0 {
                    out.push(Move::pass(p));
                    if roles[0] != 0 {
                        out.push(Move::block(p, Role::from_packed(roles[0]).unwrap()));
                    }
                    if roles[1] != 0 {
                        out.push(Move::block(p, Role::from_packed(roles[1]).unwrap()));
                    }
                }
            }
        }
        Phase::AwaitProve => {
            out.push(Move::concede(work.claimant));
            for i in 0..2 {
                if work.live[work.claimant as usize][i] == work.claim_role {
                    out.push(Move::prove(work.claimant, i as u8));
                }
            }
        }
        Phase::AwaitLoseInfluence => {
            for i in 0..2 {
                if work.live[work.lose_player as usize][i] != 0 {
                    out.push(Move::reveal(work.lose_player, i as u8));
                }
            }
        }
        Phase::AwaitExchange => {
            let (_, n) = work.exchange_pool(work.actor);
            for i in 0..n {
                for j in (i + 1)..n {
                    out.push(Move::return_cards(work.actor, i, j));
                }
            }
        }
    }
    out
}
