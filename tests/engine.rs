use coup::engine::{apply, legal_commands, project, Command, Game, Phase, Reject, Role, Viewer};

fn names(n: usize) -> Vec<String> {
    (0..n).map(|i| format!("P{i}")).collect()
}

fn pass_kind(mut game: Game, challenge: bool, block: bool, block_challenge: bool) -> Game {
    loop {
        let pending = match &game.phase {
            Phase::AwaitingActionChallenge { pending, .. } if challenge => pending.clone(),
            Phase::AwaitingBlock { pending, .. } if block => pending.clone(),
            Phase::AwaitingBlockChallenge { pending, .. } if block_challenge => pending.clone(),
            _ => return game,
        };
        if pending.is_empty() {
            return game;
        }
        game = apply(game, pending[0], Command::Pass).unwrap();
    }
}

fn pass_challenges(game: Game) -> Game {
    pass_kind(game, true, false, false)
}

fn pass_window(game: Game) -> Game {
    pass_kind(game, true, true, true)
}

fn three_player() -> Game {
    Game::rigged(
        names(3),
        vec![
            vec![Role::Duke, Role::Assassin],
            vec![Role::Captain, Role::Contessa],
            vec![Role::Ambassador, Role::Duke],
        ],
        vec![
            Role::Assassin,
            Role::Assassin,
            Role::Captain,
            Role::Captain,
            Role::Ambassador,
            Role::Ambassador,
            Role::Contessa,
            Role::Contessa,
            Role::Duke,
        ],
        vec![2, 2, 2],
        0,
    )
}

#[test]
fn two_player_starting_coins() {
    let game = Game::new(names(2), 7);
    assert_eq!(game.players[0].coins, 1);
    assert_eq!(game.players[1].coins, 2);
    assert_eq!(game.treasury, 47);
    assert_eq!(game.deck.len(), 11);
}

#[test]
fn three_player_starting_coins() {
    let game = Game::new(names(3), 3);
    assert!(game.players.iter().all(|p| p.coins == 2));
    assert_eq!(game.treasury, 44);
}

#[test]
fn income_adds_one_and_advances() {
    let game = apply(three_player(), 0, Command::Income).unwrap();
    assert_eq!(game.players[0].coins, 3);
    assert_eq!(game.phase, Phase::AwaitingAction { actor: 1 });
}

#[test]
fn foreign_aid_can_be_blocked_by_duke() {
    let mut game = apply(three_player(), 0, Command::ForeignAid).unwrap();
    game = apply(game, 1, Command::Pass).unwrap();
    game = apply(game, 2, Command::Block { role: Role::Duke }).unwrap();
    game = pass_window(game);
    assert_eq!(game.players[0].coins, 2);
    assert_eq!(game.phase, Phase::AwaitingAction { actor: 1 });
}

#[test]
fn tax_unchallenged_takes_three() {
    let game = pass_challenges(apply(three_player(), 0, Command::Tax).unwrap());
    assert_eq!(game.players[0].coins, 5);
}

#[test]
fn failed_tax_challenge_costs_influence_and_cancels_tax() {
    let mut game = apply(three_player(), 0, Command::Tax).unwrap();
    game = apply(game, 1, Command::Challenge).unwrap();
    game = apply(game, 0, Command::Prove { hidden_index: 0 }).unwrap();
    game = apply(game, 1, Command::Reveal { hidden_index: 0 }).unwrap();
    assert_eq!(game.players[0].coins, 5);
    assert_eq!(game.players[1].hidden.len(), 1);
}

#[test]
fn successful_challenge_refunds_assassination_and_cancels_it() {
    let mut game = three_player();
    game.players[0].coins = 3;
    game.treasury = 43;
    game.players[0].hidden = vec![Role::Duke, Role::Captain];
    game.deck = vec![
        Role::Assassin,
        Role::Assassin,
        Role::Assassin,
        Role::Captain,
        Role::Ambassador,
        Role::Ambassador,
        Role::Contessa,
        Role::Contessa,
        Role::Duke,
    ];
    game.assert_invariants();
    game = apply(game, 0, Command::Assassinate { target: 1 }).unwrap();
    assert_eq!(game.players[0].coins, 0);
    game = apply(game, 1, Command::Challenge).unwrap();
    game = apply(game, 0, Command::Concede).unwrap();
    game = apply(game, 0, Command::Reveal { hidden_index: 0 }).unwrap();
    assert_eq!(game.players[0].coins, 3);
    assert_eq!(game.players[0].hidden.len(), 1);
    assert_eq!(game.players[1].hidden.len(), 2);
    assert_eq!(game.phase, Phase::AwaitingAction { actor: 1 });
}

#[test]
fn blocked_assassination_keeps_coins_spent() {
    let mut start = three_player();
    start.players[0].coins = 3;
    start.treasury = 43;
    start.assert_invariants();
    let mut game = apply(start, 0, Command::Assassinate { target: 1 }).unwrap();
    game = pass_challenges(game);
    game = apply(
        game,
        1,
        Command::Block {
            role: Role::Contessa,
        },
    )
    .unwrap();
    game = pass_window(game);
    assert_eq!(game.players[0].coins, 0);
    assert_eq!(game.players[1].hidden.len(), 2);
}

#[test]
fn assassination_double_loss_after_failed_challenge() {
    let mut start = three_player();
    start.players[0].coins = 3;
    start.treasury = 43;
    start.assert_invariants();
    let mut game = apply(start, 0, Command::Assassinate { target: 1 }).unwrap();
    game = apply(game, 1, Command::Challenge).unwrap();
    game = apply(game, 0, Command::Prove { hidden_index: 1 }).unwrap();
    game = apply(game, 1, Command::Reveal { hidden_index: 0 }).unwrap();
    assert_eq!(game.players[1].hidden.len(), 1);
    game = apply(game, 1, Command::Pass).unwrap();
    assert!(!game.players[1].alive());
}

#[test]
fn steal_takes_at_most_two() {
    let mut game = three_player();
    game.players[1].coins = 1;
    game.treasury = 45;
    game.assert_invariants();
    let game = pass_window(apply(game, 0, Command::Steal { target: 1 }).unwrap());
    assert_eq!(game.players[0].coins, 3);
    assert_eq!(game.players[1].coins, 0);
}

#[test]
fn steal_from_zero_takes_nothing() {
    let mut game = three_player();
    game.players[1].coins = 0;
    game.treasury = 46;
    game.assert_invariants();
    let game = pass_window(apply(game, 0, Command::Steal { target: 1 }).unwrap());
    assert_eq!(game.players[0].coins, 2);
    assert_eq!(game.players[1].coins, 0);
}

#[test]
fn exchange_keeps_influence_count() {
    let mut game = pass_challenges(apply(three_player(), 0, Command::Exchange).unwrap());
    let Phase::AwaitingExchange { drawn, .. } = &game.phase else {
        panic!("expected exchange");
    };
    assert_eq!(drawn.len(), 2);
    game = apply(
        game,
        0,
        Command::Keep {
            indices: vec![0, 2],
        },
    )
    .unwrap();
    assert_eq!(game.players[0].hidden.len(), 2);
    assert_eq!(game.deck.len(), 9);
}

#[test]
fn mandatory_coup_at_ten_coins() {
    let mut game = three_player();
    game.players[0].coins = 10;
    game.treasury = 36;
    game.assert_invariants();
    assert_eq!(
        apply(game.clone(), 0, Command::Income).unwrap_err(),
        Reject::MustCoup
    );
    let legal = legal_commands(&game, 0);
    assert!(legal.iter().all(|c| matches!(c, Command::Coup { .. })));
    let game = apply(game, 0, Command::Coup { target: 1 }).unwrap();
    assert_eq!(game.players[0].coins, 3);
    assert!(matches!(
        game.phase,
        Phase::AwaitingInfluenceLoss { player: 1, .. }
    ));
}

#[test]
fn coup_cannot_be_challenged_or_blocked() {
    let mut game = three_player();
    game.players[0].coins = 7;
    game.treasury = 39;
    game.assert_invariants();
    let game = apply(game, 0, Command::Coup { target: 2 }).unwrap();
    assert!(legal_commands(&game, 1).is_empty());
    assert_eq!(
        apply(game, 1, Command::Challenge).unwrap_err(),
        Reject::WrongPhase
    );
}

#[test]
fn projection_hides_foreign_cards_and_exchange_draws() {
    let game = three_player();
    let view = project(&game, Viewer::Player(0));
    assert_eq!(
        view.players[0].hidden.as_ref().unwrap(),
        &game.players[0].hidden
    );
    assert!(view.players[1].hidden.is_none());
    let json = serde_json::to_string(&view).unwrap();
    assert!(!json.contains("\"hidden\":[\"captain\""));
    let exchanging = pass_challenges(apply(game, 0, Command::Exchange).unwrap());
    let other = project(&exchanging, Viewer::Player(1));
    match other.phase {
        coup::engine::PhaseView::AwaitingExchange { cards, .. } => assert!(cards.is_none()),
        other => panic!("unexpected {other:?}"),
    }
    let mine = project(&exchanging, Viewer::Player(0));
    match mine.phase {
        coup::engine::PhaseView::AwaitingExchange { cards, .. } => {
            assert_eq!(cards.unwrap().len(), 4)
        }
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn concede_is_legal_even_with_the_card() {
    let mut game = apply(three_player(), 0, Command::Tax).unwrap();
    game = apply(game, 2, Command::Challenge).unwrap();
    let legal = legal_commands(&game, 0);
    assert!(legal.contains(&Command::Concede));
    assert!(legal.contains(&Command::Prove { hidden_index: 0 }));
}
