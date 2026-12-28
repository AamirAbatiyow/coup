use coup_wasm::{
    apply, check_invariants, create_game, legal_moves_for_player, view_from_state, ApplyResult,
    Command, ErrorCode, Phase, PlayerId, Role,
};

fn game(players: &[&str], seed: u32) -> coup_wasm::GameState {
    create_game(
        &players.iter().map(|id| id.to_string()).collect::<Vec<_>>(),
        seed,
        None,
        None,
    )
    .expect("setup")
}

fn pid(id: &str) -> PlayerId {
    PlayerId(id.to_string())
}

fn apply_ok(state: &coup_wasm::GameState, player: &str, command: Command) -> coup_wasm::GameState {
    match apply(state, &pid(player), &command) {
        ApplyResult::Ok(next) => {
            check_invariants(&next).expect("invariants");
            next
        }
        ApplyResult::Err(error) => panic!("unexpected error: {error:?}"),
    }
}

fn apply_err(state: &coup_wasm::GameState, player: &str, command: Command) -> ErrorCode {
    match apply(state, &pid(player), &command) {
        ApplyResult::Ok(_) => panic!("expected rejection"),
        ApplyResult::Err(error) => error.code,
    }
}

fn force_roles(state: &mut coup_wasm::GameState, player: &str, roles: [Role; 2]) {
    let mut pool: Vec<coup_wasm::Card> = state
        .players
        .iter()
        .flat_map(|entry| {
            entry
                .influences
                .iter()
                .chain(entry.revealed.iter())
                .cloned()
        })
        .chain(state.deck.iter().cloned())
        .collect();
    let mut taken = Vec::new();
    for role in roles {
        let index = pool
            .iter()
            .position(|card| card.role == role)
            .expect("role still available");
        taken.push(pool.remove(index));
    }
    for entry in &mut state.players {
        if entry.id.as_str() == player {
            entry.influences = taken.clone();
            continue;
        }
        let count = entry.influences.len();
        entry.influences = pool.drain(..count).collect();
    }
    state.deck = pool;
}

fn pass_all_pending(state: &coup_wasm::GameState) -> coup_wasm::GameState {
    let mut current = state.clone();
    loop {
        let pending = match &current.phase {
            Phase::AwaitActionChallenge { pending, .. }
            | Phase::AwaitBlock { pending, .. }
            | Phase::AwaitBlockChallenge { pending, .. } => pending.clone(),
            _ => return current,
        };
        if pending.is_empty() {
            return current;
        }
        current = apply_ok(&current, pending[0].as_str(), Command::Pass);
    }
}

#[test]
fn two_player_starting_coins_follow_official_rule() {
    let state = game(&["a", "b"], 7);
    assert_eq!(state.players[0].coins, 1);
    assert_eq!(state.players[1].coins, 2);
    assert_eq!(state.players[0].influences.len(), 2);
    check_invariants(&state).unwrap();
}

#[test]
fn three_player_starting_coins_are_two_each() {
    let state = game(&["a", "b", "c"], 3);
    assert!(state.players.iter().all(|player| player.coins == 2));
}

#[test]
fn income_takes_one_coin_and_ends_turn() {
    let state = game(&["a", "b"], 1);
    let next = apply_ok(&state, "a", Command::Income);
    assert_eq!(next.players[0].coins, 2);
    assert_eq!(next.actor.as_str(), "b");
    assert!(matches!(next.phase, Phase::AwaitAction { .. }));
}

#[test]
fn must_coup_at_ten_coins() {
    let mut state = game(&["a", "b"], 1);
    state.players[0].coins = 10;
    state.treasury = state.bank - 12;
    let legal = legal_moves_for_player(&view_from_state(&state), &pid("a")).unwrap();
    assert_eq!(legal, vec![Command::Coup { target: pid("b") }]);
    assert_eq!(apply_err(&state, "a", Command::Income), ErrorCode::MustCoup);
}

#[test]
fn tax_opens_challenge_and_pays_after_all_pass() {
    let state = game(&["a", "b", "c"], 11);
    let challenged = apply_ok(&state, "a", Command::Tax);
    assert!(matches!(
        challenged.phase,
        Phase::AwaitActionChallenge { .. }
    ));
    let resolved = pass_all_pending(&challenged);
    assert_eq!(resolved.players[0].coins, 5);
    assert_eq!(resolved.actor.as_str(), "b");
}

#[test]
fn failed_tax_claim_cancels_action() {
    let mut state = game(&["a", "b"], 2);
    force_roles(&mut state, "a", [Role::Captain, Role::Contessa]);
    let opened = apply_ok(&state, "a", Command::Tax);
    let prove = apply_ok(&opened, "b", Command::Challenge);
    let conceded = apply_ok(&prove, "a", Command::Concede);
    let finished = if matches!(conceded.phase, Phase::AwaitLoseInfluence { .. }) {
        apply_ok(&conceded, "a", Command::Reveal { influence_index: 0 })
    } else {
        conceded
    };
    assert_eq!(finished.players[0].coins, 1);
    assert_eq!(finished.actor.as_str(), "b");
}

#[test]
fn assassinate_refunds_when_claim_fails() {
    let mut state = game(&["a", "b"], 4);
    state.players[0].coins = 5;
    state.treasury = state.bank - 7;
    force_roles(&mut state, "a", [Role::Duke, Role::Captain]);
    let opened = apply_ok(&state, "a", Command::Assassinate { target: pid("b") });
    assert_eq!(opened.players[0].coins, 2);
    let challenged = apply_ok(&opened, "b", Command::Challenge);
    let conceded = apply_ok(&challenged, "a", Command::Concede);
    let finished = if matches!(conceded.phase, Phase::AwaitLoseInfluence { .. }) {
        apply_ok(&conceded, "a", Command::Reveal { influence_index: 0 })
    } else {
        conceded
    };
    assert_eq!(finished.players[0].coins, 5);
}

#[test]
fn steal_takes_at_most_two_coins() {
    let mut state = game(&["a", "b"], 5);
    state.players[1].coins = 1;
    state.treasury = state.bank - 2;
    let opened = apply_ok(&state, "a", Command::Steal { target: pid("b") });
    let passed = pass_all_pending(&opened);
    let blocked = pass_all_pending(&passed);
    assert_eq!(blocked.players[0].coins, 2);
    assert_eq!(blocked.players[1].coins, 0);
}

#[test]
fn foreign_aid_can_be_blocked_by_duke_claim() {
    let state = game(&["a", "b"], 8);
    let opened = apply_ok(&state, "a", Command::ForeignAid);
    assert!(matches!(opened.phase, Phase::AwaitBlock { .. }));
    let blocked = apply_ok(&opened, "b", Command::Block { role: Role::Duke });
    let resolved = pass_all_pending(&blocked);
    assert_eq!(resolved.players[0].coins, 1);
    assert_eq!(resolved.actor.as_str(), "b");
}

#[test]
fn coup_forces_influence_loss() {
    let mut state = game(&["a", "b"], 9);
    state.players[0].coins = 7;
    state.treasury = state.bank - 9;
    let next = apply_ok(&state, "a", Command::Coup { target: pid("b") });
    let finished = if matches!(next.phase, Phase::AwaitLoseInfluence { .. }) {
        apply_ok(&next, "b", Command::Reveal { influence_index: 0 })
    } else {
        next
    };
    assert_eq!(finished.players[1].influences.len(), 1);
    assert_eq!(finished.players[0].coins, 0);
}

#[test]
fn exchange_returns_two_cards_and_keeps_influence_count() {
    let state = game(&["a", "b"], 12);
    let opened = apply_ok(&state, "a", Command::Exchange);
    let pending = pass_all_pending(&opened);
    let Phase::AwaitExchange { drawn, actor } = &pending.phase else {
        panic!("expected exchange, got {:?}", pending.phase);
    };
    assert_eq!(actor.as_str(), "a");
    assert_eq!(drawn.len(), 2);
    let legal = legal_moves_for_player(&view_from_state(&pending), &pid("a")).unwrap();
    let Command::ReturnCards { card_ids } = legal[0].clone() else {
        panic!("expected returnCards");
    };
    let finished = apply_ok(&pending, "a", Command::ReturnCards { card_ids });
    assert_eq!(finished.players[0].influences.len(), 2);
    assert_eq!(finished.actor.as_str(), "b");
}

#[test]
fn out_of_turn_action_is_rejected() {
    let state = game(&["a", "b"], 1);
    assert_eq!(apply_err(&state, "b", Command::Income), ErrorCode::NotActor);
}

#[test]
fn cannot_target_self() {
    let mut state = game(&["a", "b"], 1);
    state.players[0].coins = 7;
    state.treasury = state.bank - 9;
    assert_eq!(
        apply_err(&state, "a", Command::Coup { target: pid("a") }),
        ErrorCode::CannotTargetSelf
    );
}
