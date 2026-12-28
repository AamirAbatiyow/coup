use coup_bitpack::*;

fn game(n: u8) -> PackedState {
    PackedState::new_game(n, 7).unwrap()
}

fn apply_ok(state: PackedState, mv: Move) -> PackedState {
    let next = state.apply(mv).expect("legal move");
    next.check_invariants().expect("invariants");
    next
}

fn pass_all(mut state: PackedState) -> PackedState {
    loop {
        let moves = state.legal_moves();
        let pass = moves
            .as_slice()
            .iter()
            .copied()
            .find(|m| m.kind == MoveKind::Pass);
        match pass {
            Some(mv) => state = apply_ok(state, mv),
            None => return state,
        }
    }
}

#[test]
fn packed_state_is_copy_and_small() {
    fn assert_copy<T: Copy>() {}
    assert_copy::<PackedState>();
    assert_copy::<Move>();
    assert_copy::<MoveList>();
    assert!(packed_state_size() < 128);
    assert!(work_state_size() < 128);
    assert_eq!(packed_state_size(), 48);
}

#[test]
fn two_player_starting_coins() {
    let state = game(2);
    assert_eq!(state.coins(0), Some(1));
    assert_eq!(state.coins(1), Some(2));
    assert_eq!(state.court_len(), 11);
    assert_eq!(state.treasury(), 47);
    state.check_invariants().unwrap();
}

#[test]
fn three_player_starting_coins() {
    let state = game(3);
    assert_eq!(state.coins(0), Some(2));
    assert_eq!(state.coins(1), Some(2));
    assert_eq!(state.coins(2), Some(2));
    assert_eq!(state.court_len(), 9);
}

#[test]
fn income_takes_one() {
    let state = apply_ok(game(3), Move::income(0));
    assert_eq!(state.coins(0), Some(3));
    assert_eq!(state.phase(), Phase::AwaitAction);
    assert_eq!(state.current_player(), Some(1));
}

#[test]
fn foreign_aid_opens_block_window() {
    let state = apply_ok(game(3), Move::foreign_aid(0));
    assert_eq!(state.phase(), Phase::AwaitBlock);
    let moves = state.legal_moves();
    assert!(moves.as_slice().iter().any(|m| m.kind == MoveKind::Block));
}

#[test]
fn tax_challenge_window_then_resolve() {
    let state = apply_ok(game(3), Move::tax(0));
    assert_eq!(state.phase(), Phase::AwaitActionChallenge);
    let state = pass_all(state);
    assert_eq!(state.coins(0), Some(5));
    assert_eq!(state.current_player(), Some(1));
}

#[test]
fn must_coup_at_ten() {
    let mut work = PackedState::new_game(3, 1).unwrap().to_work().unwrap();
    work.coins[0] = 10;
    work.treasury = work.bank - 10 - work.coins[1] - work.coins[2];
    let state = PackedState::from_work(&work);
    let moves = state.legal_moves();
    assert!(moves.as_slice().iter().all(|m| m.kind == MoveKind::Coup));
    assert!(state.apply(Move::income(0)).is_err());
}

#[test]
fn coup_forces_influence_loss() {
    let mut work = PackedState::new_game(2, 3).unwrap().to_work().unwrap();
    work.coins[0] = 7;
    work.treasury = work.bank - 7 - work.coins[1];
    let state = PackedState::from_work(&work);
    let state = apply_ok(state, Move::coup(0, 1));
    // Target has 2 influence, so a reveal choice is pending.
    assert_eq!(state.phase(), Phase::AwaitLoseInfluence);
    let reveal = state
        .legal_moves()
        .as_slice()
        .iter()
        .copied()
        .find(|m| m.kind == MoveKind::Reveal)
        .unwrap();
    let state = apply_ok(state, reveal);
    assert_eq!(state.phase(), Phase::AwaitAction);
}

#[test]
fn assassinate_refunds_on_failed_claim() {
    let mut work = PackedState::new_game(2, 9).unwrap().to_work().unwrap();
    work.coins[0] = 3;
    work.treasury = work.bank - 3 - work.coins[1];
    // Force actor to hold no Assassin so a challenge can succeed via concede,
    // or we just concede regardless.
    let state = PackedState::from_work(&work);
    let state = apply_ok(state, Move::assassinate(0, 1));
    assert_eq!(state.coins(0), Some(0));
    let state = apply_ok(state, Move::challenge(1));
    assert_eq!(state.phase(), Phase::AwaitProve);
    let state = apply_ok(state, Move::concede(0));
    // Claim failed: 3 coins refunded, actor lost influence.
    assert_eq!(state.coins(0), Some(3));
}

#[test]
fn steal_takes_min_two() {
    let mut state = game(2);
    state = apply_ok(state, Move::steal(0, 1));
    state = pass_all(state); // action challenge
    if state.phase() == Phase::AwaitBlock {
        state = pass_all(state);
    }
    // After unblocked steal, player 0 should have gained min(2, target coins).
    // Starting coins: p0=1, p1=2, so steal 2 -> p0=3, p1=0.
    if state.phase() == Phase::AwaitAction {
        assert_eq!(state.coins(0), Some(3));
        assert_eq!(state.coins(1), Some(0));
    }
}

#[test]
fn exchange_keeps_influence_count() {
    let mut state = apply_ok(game(3), Move::exchange(0));
    state = pass_all(state);
    assert_eq!(state.phase(), Phase::AwaitExchange);
    let ret = state.legal_moves().as_slice()[0];
    state = apply_ok(state, ret);
    let live = state.live_roles(0).unwrap();
    let live_n = live.iter().filter(|r| r.is_some()).count();
    assert_eq!(live_n, 2);
    assert_eq!(state.court_len(), 9);
}

#[test]
fn concede_is_always_legal_when_proving() {
    let state = apply_ok(game(3), Move::tax(0));
    let state = apply_ok(state, Move::challenge(1));
    let moves = state.legal_moves();
    assert!(moves.as_slice().iter().any(|m| m.kind == MoveKind::Concede));
}

#[test]
fn pack_roundtrip_after_deal() {
    for n in 2..=6 {
        let state = PackedState::new_game(n, 99 + n as u64).unwrap();
        let words = state.words();
        let again = PackedState::from_words(words).unwrap();
        assert_eq!(state, again);
        assert_eq!(state.to_work().unwrap(), again.to_work().unwrap());
    }
}

#[test]
fn rejects_illegal_setup() {
    assert!(PackedState::new_game(1, 1).is_err());
    assert!(PackedState::new_game(7, 1).is_err());
}

#[test]
fn pack_roundtrip_during_random_play() {
    let mut state = PackedState::new_game(5, 1234).unwrap();
    for i in 0..80u32 {
        if state.is_over() {
            break;
        }
        let moves = state.legal_moves();
        let mv = moves.as_slice()[i as usize % moves.len()];
        state = apply_ok(state, mv);
        let again = PackedState::from_words(state.words()).unwrap();
        assert_eq!(state, again);
    }
}

#[test]
fn steal_from_zero_is_legal() {
    let mut work = PackedState::new_game(2, 4).unwrap().to_work().unwrap();
    work.coins[1] = 0;
    work.treasury = work.bank - work.coins[0];
    let mut state = PackedState::from_work(&work);
    state = apply_ok(state, Move::steal(0, 1));
    state = pass_all(state);
    if state.phase() == Phase::AwaitBlock {
        state = pass_all(state);
    }
    if state.phase() == Phase::AwaitAction {
        assert_eq!(state.coins(0), Some(1));
        assert_eq!(state.coins(1), Some(0));
    }
}

#[test]
fn smoke_random_games() {
    for i in 0..200u32 {
        let n = 2 + (i % 5) as u8;
        let result = play_packed(n, 1000 + i as u64, DEFAULT_STEP_CAP).unwrap();
        assert!(result.finished);
        assert!(result.winner.is_some());
    }
}
