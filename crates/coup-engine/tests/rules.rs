use coup_engine::{
    apply, assert_invariants, create_game, create_game_from_setup, create_rng,
    hidden_card_ids_for_viewer, legal_moves, project_state_for_player, ApplyResult, Command,
    CreateGameInput, ErrorCode, GameSetup, GameSetupPlayer, GameState, Phase, Role,
};

fn setup(players: Vec<GameSetupPlayer>, deck: Vec<Role>, actor: &str, coins: &[i32]) -> GameState {
    let treasury = 50 - coins.iter().sum::<i32>();
    let state = create_game_from_setup(&GameSetup {
        players,
        deck,
        treasury,
        actor: actor.into(),
        bank: Some(50),
    })
    .expect("setup");
    assert_invariants(&state);
    state
}

fn p(id: &str, coins: i32, influences: Vec<Role>, revealed: Vec<Role>) -> GameSetupPlayer {
    GameSetupPlayer {
        id: id.into(),
        coins,
        influences,
        revealed,
    }
}

fn three(a: GameSetupPlayer, b: GameSetupPlayer, c: GameSetupPlayer) -> GameState {
    let mut used = [0usize; 5];
    for player in [&a, &b, &c] {
        for role in player.influences.iter().chain(player.revealed.iter()) {
            used[coup_engine::role_index(*role)] += 1;
        }
    }
    let mut deck = Vec::new();
    for role in coup_engine::ROLES {
        let have = used[coup_engine::role_index(role)];
        for _ in have..3 {
            deck.push(role);
        }
    }
    let coins = [a.coins, b.coins, c.coins];
    setup(vec![a, b, c], deck, "A", &coins)
}

fn default_three() -> GameState {
    three(
        p("A", 2, vec![Role::Duke, Role::Assassin], vec![]),
        p("B", 2, vec![Role::Captain, Role::Ambassador], vec![]),
        p("C", 2, vec![Role::Contessa, Role::Duke], vec![]),
    )
}

fn must_apply(state: &GameState, player: &str, command: Command) -> GameState {
    let mut rng = create_rng(1);
    match apply(state, player, &command, &mut rng) {
        ApplyResult::Ok(next) => {
            assert_invariants(&next);
            next
        }
        ApplyResult::Err(err) => panic!("{player} {} failed: {} {}", command.kind(), err.code.as_str(), err.message),
    }
}

fn must_reject(state: &GameState, player: &str, command: Command, code: ErrorCode) {
    let mut rng = create_rng(1);
    match apply(state, player, &command, &mut rng) {
        ApplyResult::Ok(_) => panic!("expected reject {}", code.as_str()),
        ApplyResult::Err(err) => assert_eq!(err.code, code),
    }
}

fn pass_challenges(mut state: GameState) -> GameState {
    while matches!(
        state.phase,
        Phase::AwaitActionChallenge { .. } | Phase::AwaitBlockChallenge { .. }
    ) {
        let pending = match &state.phase {
            Phase::AwaitActionChallenge { pending, .. } | Phase::AwaitBlockChallenge { pending, .. } => {
                pending[0].clone()
            }
            _ => break,
        };
        state = must_apply(&state, &pending, Command::Pass);
    }
    state
}

fn pass_blocks(mut state: GameState) -> GameState {
    while let Phase::AwaitBlock { pending, .. } = &state.phase {
        let pending = pending[0].clone();
        state = must_apply(&state, &pending, Command::Pass);
    }
    state
}

fn player<'a>(state: &'a GameState, id: &str) -> &'a coup_engine::PlayerState {
    state.players.iter().find(|p| p.id == id).unwrap()
}

#[test]
fn two_player_starting_coins() {
    let ids = vec!["A".into(), "B".into()];
    let mut rng = create_rng(7);
    let state = create_game(
        CreateGameInput {
            player_ids: &ids,
            starting_player_id: Some("A"),
            bank: None,
        },
        &mut rng,
    )
    .unwrap();
    assert_eq!(player(&state, "A").coins, 1);
    assert_eq!(player(&state, "B").coins, 2);
    assert_eq!(state.deck.len(), 11);
}

#[test]
fn mandatory_coup_at_ten() {
    let state = three(
        p("A", 10, vec![Role::Duke, Role::Assassin], vec![]),
        p("B", 2, vec![Role::Captain, Role::Ambassador], vec![]),
        p("C", 2, vec![Role::Contessa, Role::Duke], vec![]),
    );
    must_reject(&state, "A", Command::Income, ErrorCode::MustCoup);
    must_reject(&state, "A", Command::ForeignAid, ErrorCode::MustCoup);
    must_reject(&state, "A", Command::Tax, ErrorCode::MustCoup);
    must_reject(
        &state,
        "A",
        Command::Assassinate { target: "B".into() },
        ErrorCode::MustCoup,
    );
    must_reject(
        &state,
        "A",
        Command::Steal { target: "B".into() },
        ErrorCode::MustCoup,
    );
    must_reject(&state, "A", Command::Exchange, ErrorCode::MustCoup);
    let after = must_apply(&state, "A", Command::Coup { target: "B".into() });
    assert!(matches!(after.phase, Phase::AwaitLoseInfluence { .. }));
}

#[test]
fn steal_amounts() {
    let mut state = three(
        p("A", 2, vec![Role::Captain, Role::Duke], vec![]),
        p("B", 0, vec![Role::Contessa, Role::Ambassador], vec![]),
        p("C", 2, vec![Role::Assassin, Role::Duke], vec![]),
    );
    state = must_apply(&state, "A", Command::Steal { target: "B".into() });
    state = pass_blocks(pass_challenges(state));
    assert_eq!(player(&state, "A").coins, 2);
    assert_eq!(player(&state, "B").coins, 0);

    let mut state = three(
        p("A", 2, vec![Role::Captain, Role::Duke], vec![]),
        p("B", 1, vec![Role::Contessa, Role::Ambassador], vec![]),
        p("C", 2, vec![Role::Assassin, Role::Duke], vec![]),
    );
    state = must_apply(&state, "A", Command::Steal { target: "B".into() });
    state = pass_blocks(pass_challenges(state));
    assert_eq!(player(&state, "A").coins, 3);
    assert_eq!(player(&state, "B").coins, 0);
}

#[test]
fn assassinate_refund_and_double_loss() {
    let mut state = three(
        p("A", 5, vec![Role::Duke, Role::Captain], vec![]),
        p("B", 2, vec![Role::Contessa, Role::Ambassador], vec![]),
        p("C", 2, vec![Role::Assassin, Role::Duke], vec![]),
    );
    state = must_apply(&state, "A", Command::Assassinate { target: "B".into() });
    assert_eq!(player(&state, "A").coins, 2);
    state = must_apply(&state, "B", Command::Challenge);
    state = must_apply(&state, "A", Command::Concede);
    assert_eq!(player(&state, "A").coins, 5);
    if matches!(state.phase, Phase::AwaitLoseInfluence { .. }) {
        state = must_apply(&state, "A", Command::Reveal { influence_index: 0 });
    }
    assert_eq!(player(&state, "A").influences.len(), 1);

    let mut state = three(
        p("A", 5, vec![Role::Assassin, Role::Duke], vec![]),
        p("B", 2, vec![Role::Captain, Role::Ambassador], vec![]),
        p("C", 2, vec![Role::Contessa, Role::Duke], vec![]),
    );
    state = must_apply(&state, "A", Command::Assassinate { target: "B".into() });
    state = must_apply(&state, "B", Command::Challenge);
    state = must_apply(&state, "A", Command::Prove { influence_index: 0 });
    assert!(matches!(state.phase, Phase::AwaitLoseInfluence { .. }));
    state = must_apply(&state, "B", Command::Reveal { influence_index: 0 });
    assert_eq!(player(&state, "B").influences.len(), 1);
    state = pass_blocks(pass_challenges(state));
    assert_eq!(player(&state, "B").influences.len(), 0);
}

#[test]
fn contessa_block_keeps_fee() {
    let mut state = three(
        p("A", 5, vec![Role::Assassin, Role::Duke], vec![]),
        p("B", 2, vec![Role::Contessa, Role::Ambassador], vec![]),
        p("C", 2, vec![Role::Captain, Role::Duke], vec![]),
    );
    state = must_apply(&state, "A", Command::Assassinate { target: "B".into() });
    state = pass_challenges(state);
    assert!(matches!(state.phase, Phase::AwaitBlock { .. }));
    state = must_apply(&state, "B", Command::Block { role: Role::Contessa });
    state = pass_challenges(state);
    assert_eq!(player(&state, "A").coins, 2);
    assert_eq!(player(&state, "B").influences.len(), 2);
}

#[test]
fn exchange_keeps_influence_count() {
    let mut state = default_three();
    let deck_before = state.deck.len();
    state = must_apply(&state, "A", Command::Exchange);
    state = pass_challenges(state);
    let Phase::AwaitExchange { drawn, .. } = &state.phase else {
        panic!("expected exchange");
    };
    assert_eq!(drawn.len(), 2);
    assert_eq!(state.deck.len(), deck_before - 2);
    let mut pool = player(&state, "A").influences.clone();
    pool.extend(drawn.clone());
    state = must_apply(
        &state,
        "A",
        Command::ReturnCards {
            card_ids: [pool[0].id.clone(), pool[1].id.clone()],
        },
    );
    assert_eq!(player(&state, "A").influences.len(), 2);
    assert_eq!(state.deck.len(), deck_before);
}

#[test]
fn exchange_with_one_influence_draws_two_and_keeps_one() {
    let mut state = three(
        p("A", 2, vec![Role::Ambassador], vec![Role::Duke]),
        p("B", 2, vec![Role::Captain, Role::Assassin], vec![]),
        p("C", 2, vec![Role::Contessa, Role::Duke], vec![]),
    );
    let deck_before = state.deck.len();
    state = must_apply(&state, "A", Command::Exchange);
    state = pass_challenges(state);
    let Phase::AwaitExchange { drawn, .. } = &state.phase else {
        panic!("expected exchange");
    };
    assert_eq!(drawn.len(), 2);
    assert_eq!(player(&state, "A").influences.len(), 1);
    let mut pool = player(&state, "A").influences.clone();
    pool.extend(drawn.clone());
    assert_eq!(pool.len(), 3);
    state = must_apply(
        &state,
        "A",
        Command::ReturnCards {
            card_ids: [pool[1].id.clone(), pool[2].id.clone()],
        },
    );
    assert_eq!(player(&state, "A").influences.len(), 1);
    assert_eq!(player(&state, "A").influences[0].id, pool[0].id);
    assert_eq!(player(&state, "A").revealed.len(), 1);
    assert_eq!(state.deck.len(), deck_before);
}

#[test]
fn first_challenge_wins() {
    let mut state = default_three();
    state = must_apply(&state, "A", Command::Tax);
    state = must_apply(&state, "B", Command::Challenge);
    must_reject(&state, "C", Command::Challenge, ErrorCode::WrongPhase);
    must_reject(&state, "B", Command::Pass, ErrorCode::WrongPhase);
}

#[test]
fn projection_hides_opponent_cards() {
    let state = default_three();
    let view = project_state_for_player(&state, "A");
    let json = serde_json::to_string(&view.players).unwrap();
    for hidden in hidden_card_ids_for_viewer(&state, "A") {
        assert!(!json.contains(&hidden), "leaked {hidden}");
    }
    let own = &player(&state, "A").influences[0].id;
    assert!(json.contains(own));
}

#[test]
fn opening_moves_exclude_coup_with_two_coins() {
    let state = default_three();
    let kinds: Vec<_> = legal_moves(&state)
        .into_iter()
        .map(|mv| mv.command.kind())
        .collect();
    assert!(kinds.contains(&"income"));
    assert!(!kinds.contains(&"coup"));
}

#[test]
fn income_and_foreign_aid() {
    let mut state = default_three();
    state = must_apply(&state, "A", Command::Income);
    assert_eq!(player(&state, "A").coins, 3);
    state = must_apply(&state, "B", Command::ForeignAid);
    state = pass_blocks(state);
    assert_eq!(player(&state, "B").coins, 4);
}
