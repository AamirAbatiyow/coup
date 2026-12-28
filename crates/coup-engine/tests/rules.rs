use coup_engine::{
    apply, check_invariants, legal_commands, new_game, new_game_ordered, project_for_player,
    winner, Action, Command, EngineError, Phase, PlayerId, Role,
};
use rand::rngs::StdRng;
use rand::SeedableRng;

fn pid(i: u8) -> PlayerId {
    PlayerId::from_index(i)
}

fn rng() -> StdRng {
    StdRng::seed_from_u64(7)
}

fn deck(roles: [Role; 15]) -> [Role; 15] {
    roles
}

fn pass_window(state: &mut coup_engine::GameState, rng: &mut StdRng) {
    let start = std::mem::discriminant(&state.phase);
    loop {
        if std::mem::discriminant(&state.phase) != start {
            break;
        }
        let mut acted = false;
        for i in 0..state.player_count {
            let id = pid(i);
            let moves = legal_commands(state, id);
            if moves.as_slice().contains(&Command::Pass) {
                *state = apply(state, id, Command::Pass, rng).unwrap();
                acted = true;
                break;
            }
        }
        if !acted {
            break;
        }
    }
}

fn reveal_first_hidden(state: &mut coup_engine::GameState, player: PlayerId, rng: &mut StdRng) {
    if let Phase::AwaitReveal { player: who, .. } = state.phase {
        assert_eq!(who, player);
        let slot = (0..2)
            .find(|slot| state.players[player.index()].hidden_role(*slot).is_some())
            .unwrap();
        *state = apply(state, player, Command::Reveal { slot }, rng).unwrap();
    }
}

#[test]
fn two_player_starting_coins() {
    let state = new_game(2, &mut rng()).unwrap();
    assert_eq!(state.players[0].coins, 1);
    assert_eq!(state.players[1].coins, 2);
    assert_eq!(state.treasury, 47);
    assert_eq!(state.deck_len, 11);
    check_invariants(&state).unwrap();
}

#[test]
fn three_to_six_start_with_two_coins() {
    for n in 3..=6 {
        let state = new_game(n, &mut rng()).unwrap();
        for i in 0..n as usize {
            assert_eq!(state.players[i].coins, 2);
        }
        assert_eq!(state.deck_len, 15 - 2 * n);
        check_invariants(&state).unwrap();
    }
}

#[test]
fn income_and_foreign_aid() {
    let mut rng = rng();
    let mut state = new_game_ordered(
        3,
        deck([
            Role::Duke,
            Role::Assassin,
            Role::Captain,
            Role::Ambassador,
            Role::Contessa,
            Role::Duke,
            Role::Assassin,
            Role::Captain,
            Role::Ambassador,
            Role::Contessa,
            Role::Duke,
            Role::Assassin,
            Role::Captain,
            Role::Ambassador,
            Role::Contessa,
        ]),
    )
    .unwrap();
    state = apply(&state, pid(0), Command::Act(Action::Income), &mut rng).unwrap();
    assert_eq!(state.players[0].coins, 3);
    assert_eq!(state.current, pid(1));

    state = apply(&state, pid(1), Command::Act(Action::ForeignAid), &mut rng).unwrap();
    pass_window(&mut state, &mut rng);
    assert_eq!(state.players[1].coins, 4);
    assert_eq!(state.current, pid(2));
}

#[test]
fn foreign_aid_block() {
    let mut rng = rng();
    let mut state = new_game(3, &mut rng).unwrap();
    state.players[0].coins = 2;
    state = apply(&state, pid(0), Command::Act(Action::ForeignAid), &mut rng).unwrap();
    state = apply(&state, pid(1), Command::Block(Role::Duke), &mut rng).unwrap();
    pass_window(&mut state, &mut rng);
    assert_eq!(state.players[0].coins, 2);
    assert_eq!(state.current, pid(1));
}

#[test]
fn mandatory_coup_at_ten() {
    let mut rng = rng();
    let mut state = new_game(3, &mut rng).unwrap();
    state.players[0].coins = 10;
    state.treasury -= 8;
    let moves = legal_commands(&state, pid(0));
    assert!(moves
        .as_slice()
        .iter()
        .all(|cmd| matches!(cmd, Command::Act(Action::Coup { .. }))));
    let err = apply(&state, pid(0), Command::Act(Action::Income), &mut rng).unwrap_err();
    assert_eq!(err, EngineError::MustCoup);
}

#[test]
fn coup_forces_influence_loss() {
    let mut rng = rng();
    let mut state = new_game(2, &mut rng).unwrap();
    state.players[0].coins = 7;
    state.treasury = 43;
    state = apply(
        &state,
        pid(0),
        Command::Act(Action::Coup { target: pid(1) }),
        &mut rng,
    )
    .unwrap();
    assert!(matches!(state.phase, Phase::AwaitReveal { player, .. } if player == pid(1)));
    state = apply(&state, pid(1), Command::Reveal { slot: 0 }, &mut rng).unwrap();
    assert_eq!(state.players[1].hidden_count(), 1);
    assert_eq!(state.current, pid(1));
}

#[test]
fn tax_challenge_refund_not_needed_and_failed_claim_loses_influence() {
    let mut rng = rng();
    let mut state = new_game_ordered(
        2,
        deck([
            Role::Captain,
            Role::Contessa,
            Role::Duke,
            Role::Ambassador,
            Role::Assassin,
            Role::Captain,
            Role::Contessa,
            Role::Duke,
            Role::Ambassador,
            Role::Assassin,
            Role::Captain,
            Role::Contessa,
            Role::Duke,
            Role::Ambassador,
            Role::Assassin,
        ]),
    )
    .unwrap();
    state = apply(&state, pid(0), Command::Act(Action::Tax), &mut rng).unwrap();
    state = apply(&state, pid(1), Command::Challenge, &mut rng).unwrap();
    state = apply(&state, pid(0), Command::Concede, &mut rng).unwrap();
    reveal_first_hidden(&mut state, pid(0), &mut rng);
    assert_eq!(state.players[0].hidden_count(), 1);
    assert_eq!(state.players[0].coins, 1);
    assert_eq!(state.current, pid(1));
}

#[test]
fn successful_tax_after_failed_challenge() {
    let mut rng = rng();
    let mut state = new_game_ordered(
        2,
        deck([
            Role::Duke,
            Role::Contessa,
            Role::Captain,
            Role::Ambassador,
            Role::Assassin,
            Role::Captain,
            Role::Contessa,
            Role::Duke,
            Role::Ambassador,
            Role::Assassin,
            Role::Captain,
            Role::Duke,
            Role::Ambassador,
            Role::Assassin,
            Role::Contessa,
        ]),
    )
    .unwrap();
    state = apply(&state, pid(0), Command::Act(Action::Tax), &mut rng).unwrap();
    state = apply(&state, pid(1), Command::Challenge, &mut rng).unwrap();
    state = apply(&state, pid(0), Command::Prove { slot: 0 }, &mut rng).unwrap();
    reveal_first_hidden(&mut state, pid(1), &mut rng);
    assert_eq!(state.players[1].hidden_count(), 1);
    assert_eq!(state.players[0].coins, 4);
}

#[test]
fn assassinate_refunds_on_failed_challenge() {
    let mut rng = rng();
    let mut state = new_game_ordered(
        2,
        deck([
            Role::Duke,
            Role::Contessa,
            Role::Captain,
            Role::Ambassador,
            Role::Assassin,
            Role::Captain,
            Role::Contessa,
            Role::Duke,
            Role::Ambassador,
            Role::Assassin,
            Role::Captain,
            Role::Duke,
            Role::Ambassador,
            Role::Assassin,
            Role::Contessa,
        ]),
    )
    .unwrap();
    state.players[0].coins = 3;
    state.treasury = 46;
    let before = state.players[0].coins;
    state = apply(
        &state,
        pid(0),
        Command::Act(Action::Assassinate { target: pid(1) }),
        &mut rng,
    )
    .unwrap();
    assert_eq!(state.players[0].coins, before - 3);
    state = apply(&state, pid(1), Command::Challenge, &mut rng).unwrap();
    state = apply(&state, pid(0), Command::Concede, &mut rng).unwrap();
    reveal_first_hidden(&mut state, pid(0), &mut rng);
    assert_eq!(state.players[0].coins, before);
    assert_eq!(state.players[0].hidden_count(), 1);
    assert_eq!(state.players[1].hidden_count(), 2);
}

#[test]
fn assassinate_coins_stay_spent_on_block() {
    let mut rng = rng();
    let mut state = new_game_ordered(
        2,
        deck([
            Role::Assassin,
            Role::Duke,
            Role::Contessa,
            Role::Captain,
            Role::Ambassador,
            Role::Assassin,
            Role::Duke,
            Role::Contessa,
            Role::Captain,
            Role::Ambassador,
            Role::Assassin,
            Role::Duke,
            Role::Contessa,
            Role::Captain,
            Role::Ambassador,
        ]),
    )
    .unwrap();
    state.players[0].coins = 3;
    state.treasury = 46;
    state = apply(
        &state,
        pid(0),
        Command::Act(Action::Assassinate { target: pid(1) }),
        &mut rng,
    )
    .unwrap();
    pass_window(&mut state, &mut rng);
    state = apply(&state, pid(1), Command::Block(Role::Contessa), &mut rng).unwrap();
    pass_window(&mut state, &mut rng);
    assert_eq!(state.players[0].coins, 0);
    assert_eq!(state.players[1].hidden_count(), 2);
}

#[test]
fn assassinate_double_loss_when_target_fails_challenge() {
    let mut rng = rng();
    let mut state = new_game_ordered(
        2,
        deck([
            Role::Assassin,
            Role::Duke,
            Role::Captain,
            Role::Ambassador,
            Role::Contessa,
            Role::Assassin,
            Role::Duke,
            Role::Captain,
            Role::Ambassador,
            Role::Contessa,
            Role::Assassin,
            Role::Duke,
            Role::Captain,
            Role::Ambassador,
            Role::Contessa,
        ]),
    )
    .unwrap();
    state.players[0].coins = 3;
    state.treasury = 46;
    state = apply(
        &state,
        pid(0),
        Command::Act(Action::Assassinate { target: pid(1) }),
        &mut rng,
    )
    .unwrap();
    state = apply(&state, pid(1), Command::Challenge, &mut rng).unwrap();
    state = apply(&state, pid(0), Command::Prove { slot: 0 }, &mut rng).unwrap();
    reveal_first_hidden(&mut state, pid(1), &mut rng);
    assert_eq!(state.players[1].hidden_count(), 1);
    assert!(matches!(state.phase, Phase::AwaitBlock { .. }));
    state = apply(&state, pid(1), Command::Pass, &mut rng).unwrap();
    assert_eq!(winner(&state), Some(pid(0)));
    assert!(!state.players[1].alive());
}

#[test]
fn steal_amounts_and_block() {
    let mut rng = rng();
    let mut state = new_game(2, &mut rng).unwrap();
    state.players[1].coins = 1;
    state.treasury = 47;
    state = apply(
        &state,
        pid(0),
        Command::Act(Action::Steal { target: pid(1) }),
        &mut rng,
    )
    .unwrap();
    pass_window(&mut state, &mut rng);
    pass_window(&mut state, &mut rng);
    assert_eq!(state.players[0].coins, 2);
    assert_eq!(state.players[1].coins, 0);

    state.players[1].coins = 0;
    state.players[0].coins = 2;
    state.treasury = 48;
    state.current = pid(0);
    state.phase = Phase::AwaitAction;
    state = apply(
        &state,
        pid(0),
        Command::Act(Action::Steal { target: pid(1) }),
        &mut rng,
    )
    .unwrap();
    pass_window(&mut state, &mut rng);
    state = apply(&state, pid(1), Command::Block(Role::Ambassador), &mut rng).unwrap();
    pass_window(&mut state, &mut rng);
    assert_eq!(state.players[0].coins, 2);
}

#[test]
fn exchange_conserves_cards() {
    let mut rng = rng();
    let mut state = new_game(3, &mut rng).unwrap();
    state = apply(&state, pid(0), Command::Act(Action::Exchange), &mut rng).unwrap();
    pass_window(&mut state, &mut rng);
    assert!(matches!(state.phase, Phase::AwaitExchange { .. }));
    let view = project_for_player(&state, pid(0)).unwrap();
    match view.phase {
        coup_engine::PhaseView::AwaitExchange { drawn, hidden, .. } => {
            assert!(drawn.is_some());
            assert!(hidden.is_some());
        }
        other => panic!("unexpected phase {other:?}"),
    }
    let other = project_for_player(&state, pid(1)).unwrap();
    match other.phase {
        coup_engine::PhaseView::AwaitExchange { drawn, hidden, .. } => {
            assert!(drawn.is_none());
            assert!(hidden.is_none());
        }
        other => panic!("unexpected phase {other:?}"),
    }
    state = apply(
        &state,
        pid(0),
        Command::ExchangeReturn {
            first: 0,
            second: 1,
        },
        &mut rng,
    )
    .unwrap();
    check_invariants(&state).unwrap();
    assert_eq!(state.players[0].hidden_count(), 2);
    assert_eq!(state.deck_len, 9);
}

#[test]
fn exchange_with_one_influence() {
    let mut rng = rng();
    let mut state = new_game(2, &mut rng).unwrap();
    state.players[0].cards[0].as_mut().unwrap().revealed = true;
    state = apply(&state, pid(0), Command::Act(Action::Exchange), &mut rng).unwrap();
    pass_window(&mut state, &mut rng);
    let moves = legal_commands(&state, pid(0));
    assert_eq!(moves.len, 3);
    state = apply(
        &state,
        pid(0),
        Command::ExchangeReturn {
            first: 1,
            second: 2,
        },
        &mut rng,
    )
    .unwrap();
    assert_eq!(state.players[0].hidden_count(), 1);
    check_invariants(&state).unwrap();
}

#[test]
fn eliminated_players_are_spectators() {
    let mut rng = rng();
    let mut state = new_game(3, &mut rng).unwrap();
    state.players[2].cards[0].as_mut().unwrap().revealed = true;
    state.players[2].cards[1].as_mut().unwrap().revealed = true;
    state.treasury += state.players[2].coins;
    state.players[2].coins = 0;
    let err = apply(&state, pid(2), Command::Act(Action::Income), &mut rng).unwrap_err();
    assert_eq!(err, EngineError::PlayerEliminated);
    assert!(legal_commands(&state, pid(2)).is_empty());
    let view = project_for_player(&state, pid(2)).unwrap();
    assert!(!view.players[2].alive);
    check_invariants(&state).unwrap();
}

#[test]
fn pass_consensus_and_duplicate_response() {
    let mut rng = rng();
    let mut state = new_game(3, &mut rng).unwrap();
    state = apply(&state, pid(0), Command::Act(Action::Tax), &mut rng).unwrap();
    state = apply(&state, pid(1), Command::Pass, &mut rng).unwrap();
    let err = apply(&state, pid(1), Command::Pass, &mut rng).unwrap_err();
    assert_eq!(err, EngineError::AlreadyResponded);
    assert!(matches!(state.phase, Phase::AwaitChallenge { .. }));
    state = apply(&state, pid(2), Command::Pass, &mut rng).unwrap();
    assert_eq!(state.players[0].coins, 5);
}

#[test]
fn projection_hides_opponent_cards_and_deck() {
    let state = new_game(4, &mut rng()).unwrap();
    for i in 0..4 {
        let view = project_for_player(&state, pid(i)).unwrap();
        let json = serde_json::to_string(&view).unwrap();
        assert!(!json.contains("\"id\""));
        assert_eq!(view.own_hidden[0], state.players[i as usize].hidden_role(0));
        assert_eq!(view.deck_len, state.deck_len);
        for j in 0..4 {
            if i != j {
                assert_eq!(view.players[j as usize].hidden_count, 2);
                assert!(view.players[j as usize]
                    .revealed
                    .iter()
                    .all(Option::is_none));
            }
        }
    }
}

#[test]
fn concede_true_claim_is_allowed() {
    let mut rng = rng();
    let mut state = new_game_ordered(
        2,
        deck([
            Role::Duke,
            Role::Contessa,
            Role::Captain,
            Role::Ambassador,
            Role::Assassin,
            Role::Captain,
            Role::Contessa,
            Role::Duke,
            Role::Ambassador,
            Role::Assassin,
            Role::Captain,
            Role::Duke,
            Role::Ambassador,
            Role::Assassin,
            Role::Contessa,
        ]),
    )
    .unwrap();
    state = apply(&state, pid(0), Command::Act(Action::Tax), &mut rng).unwrap();
    state = apply(&state, pid(1), Command::Challenge, &mut rng).unwrap();
    state = apply(&state, pid(0), Command::Concede, &mut rng).unwrap();
    reveal_first_hidden(&mut state, pid(0), &mut rng);
    assert_eq!(state.players[0].hidden_count(), 1);
    assert_eq!(state.players[0].coins, 1);
}

#[test]
fn steal_takes_two_when_target_has_two() {
    let mut rng = rng();
    let mut state = new_game(2, &mut rng).unwrap();
    state = apply(
        &state,
        pid(0),
        Command::Act(Action::Steal { target: pid(1) }),
        &mut rng,
    )
    .unwrap();
    pass_window(&mut state, &mut rng);
    pass_window(&mut state, &mut rng);
    assert_eq!(state.players[0].coins, 3);
    assert_eq!(state.players[1].coins, 0);
}

#[test]
fn failed_contessa_bluff_can_double_lose() {
    let mut rng = rng();
    let mut state = new_game_ordered(
        2,
        deck([
            Role::Assassin,
            Role::Duke,
            Role::Captain,
            Role::Ambassador,
            Role::Contessa,
            Role::Assassin,
            Role::Duke,
            Role::Captain,
            Role::Ambassador,
            Role::Contessa,
            Role::Assassin,
            Role::Duke,
            Role::Captain,
            Role::Ambassador,
            Role::Contessa,
        ]),
    )
    .unwrap();
    state.players[0].coins = 3;
    state.treasury = 46;
    state = apply(
        &state,
        pid(0),
        Command::Act(Action::Assassinate { target: pid(1) }),
        &mut rng,
    )
    .unwrap();
    pass_window(&mut state, &mut rng);
    state = apply(&state, pid(1), Command::Block(Role::Contessa), &mut rng).unwrap();
    state = apply(&state, pid(0), Command::Challenge, &mut rng).unwrap();
    state = apply(&state, pid(1), Command::Concede, &mut rng).unwrap();
    reveal_first_hidden(&mut state, pid(1), &mut rng);
    assert_eq!(winner(&state), Some(pid(0)));
    assert_eq!(state.players[0].coins, 0);
}

#[test]
fn invalid_player_count_rejected() {
    assert_eq!(
        new_game(1, &mut rng()).unwrap_err(),
        EngineError::InvalidPlayerCount
    );
    assert_eq!(
        new_game(7, &mut rng()).unwrap_err(),
        EngineError::InvalidPlayerCount
    );
}
