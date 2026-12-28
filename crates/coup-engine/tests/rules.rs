use coup_engine::{project, Action, Command, Game, GameError, Phase, PlayerId, Role};

fn pass_all_pending(game: &mut Game) {
    while let Phase::AwaitActionChallenge { pending, .. }
    | Phase::AwaitBlock { pending, .. }
    | Phase::AwaitBlockChallenge { pending, .. } = &game.phase
    {
        if pending.is_empty() {
            break;
        }
        let next = pending[0];
        game.apply(next, Command::Pass).unwrap();
    }
}

fn finish_losses(game: &mut Game) {
    while let Phase::AwaitLoseInfluence { player, .. } = game.phase {
        let cmd = game.auto_command(player).unwrap();
        game.apply(player, cmd).unwrap();
    }
}

#[test]
fn two_player_starting_coins() {
    let game = Game::new(2, 7).unwrap();
    assert_eq!(game.players[0].coins, 1);
    assert_eq!(game.players[1].coins, 2);
    assert_eq!(game.treasury, 47);
}

#[test]
fn three_player_starting_coins() {
    let game = Game::new(3, 7).unwrap();
    assert!(game.players.iter().all(|p| p.coins == 2));
    assert_eq!(game.deck.len(), 9);
}

#[test]
fn income_advances_turn() {
    let mut game = Game::new(2, 1).unwrap();
    game.apply(
        PlayerId(0),
        Command::Act {
            action: Action::Income,
        },
    )
    .unwrap();
    assert_eq!(game.players[0].coins, 2);
    assert!(matches!(game.phase, Phase::AwaitAction { actor } if actor == PlayerId(1)));
}

#[test]
fn foreign_aid_can_be_blocked() {
    let mut game = Game::new(2, 2).unwrap();
    game.apply(
        PlayerId(0),
        Command::Act {
            action: Action::ForeignAid,
        },
    )
    .unwrap();
    assert!(matches!(game.phase, Phase::AwaitBlock { .. }));
    game.apply(PlayerId(1), Command::Block { claim: Role::Duke })
        .unwrap();
    pass_all_pending(&mut game);
    finish_losses(&mut game);
    assert_eq!(game.players[0].coins, 1);
    assert!(matches!(game.phase, Phase::AwaitAction { actor } if actor == PlayerId(1)));
}

#[test]
fn tax_challenge_fail_refunds_nothing_and_cancels() {
    let mut game = Game::new(2, 3).unwrap();
    game.players[0].cards[0].role = Role::Captain;
    game.players[0].cards[1].role = Role::Contessa;
    game.apply(
        PlayerId(0),
        Command::Act {
            action: Action::Tax,
        },
    )
    .unwrap();
    game.apply(PlayerId(1), Command::Challenge).unwrap();
    game.apply(PlayerId(0), Command::Concede).unwrap();
    finish_losses(&mut game);
    assert_eq!(game.players[0].coins, 1);
    assert_eq!(game.players[0].live_count(), 1);
}

#[test]
fn assassinate_costs_three_and_can_double_kill() {
    let mut game = Game::new(2, 4).unwrap();
    game.players[0].coins = 5;
    game.treasury = 43;
    game.players[0].cards[0].role = Role::Assassin;
    game.players[0].cards[1].role = Role::Duke;
    game.players[1].cards[0].role = Role::Captain;
    game.players[1].cards[1].role = Role::Ambassador;
    game.apply(
        PlayerId(0),
        Command::Act {
            action: Action::Assassinate {
                target: PlayerId(1),
            },
        },
    )
    .unwrap();
    assert_eq!(game.players[0].coins, 2);
    game.apply(PlayerId(1), Command::Challenge).unwrap();
    game.apply(PlayerId(0), Command::Prove { card_index: 0 })
        .unwrap();
    finish_losses(&mut game);
    assert_eq!(game.players[1].live_count(), 1);
    pass_all_pending(&mut game);
    finish_losses(&mut game);
    assert!(!game.players[1].alive());
    assert!(matches!(game.phase, Phase::GameOver { winner } if winner == PlayerId(0)));
}

#[test]
fn failed_assassinate_refunds() {
    let mut game = Game::new(2, 5).unwrap();
    game.players[0].coins = 5;
    game.treasury = 43;
    game.players[0].cards[0].role = Role::Duke;
    game.players[0].cards[1].role = Role::Captain;
    game.apply(
        PlayerId(0),
        Command::Act {
            action: Action::Assassinate {
                target: PlayerId(1),
            },
        },
    )
    .unwrap();
    game.apply(PlayerId(1), Command::Challenge).unwrap();
    game.apply(PlayerId(0), Command::Concede).unwrap();
    finish_losses(&mut game);
    assert_eq!(game.players[0].coins, 5);
}

#[test]
fn ten_coins_must_coup() {
    let mut game = Game::new(2, 6).unwrap();
    game.players[0].coins = 10;
    game.treasury = 38;
    let err = game
        .apply(
            PlayerId(0),
            Command::Act {
                action: Action::Income,
            },
        )
        .unwrap_err();
    assert_eq!(err, GameError::MustCoup);
}

#[test]
fn steal_takes_at_most_two() {
    let mut game = Game::new(2, 8).unwrap();
    game.players[1].coins = 1;
    game.treasury = 47;
    game.apply(
        PlayerId(0),
        Command::Act {
            action: Action::Steal {
                target: PlayerId(1),
            },
        },
    )
    .unwrap();
    pass_all_pending(&mut game);
    finish_losses(&mut game);
    assert_eq!(game.players[0].coins, 2);
    assert_eq!(game.players[1].coins, 0);
}

#[test]
fn exchange_keeps_influence_count() {
    let mut game = Game::new(2, 9).unwrap();
    game.apply(
        PlayerId(0),
        Command::Act {
            action: Action::Exchange,
        },
    )
    .unwrap();
    pass_all_pending(&mut game);
    finish_losses(&mut game);
    let Phase::AwaitExchange { keep, pool, .. } = game.phase.clone() else {
        panic!("expected exchange, got {:?}", game.phase);
    };
    assert_eq!(keep, 2);
    assert_eq!(pool.len(), 4);
    game.apply(PlayerId(0), Command::ExchangeKeep { keep: vec![0, 2] })
        .unwrap();
    assert_eq!(game.players[0].live_count(), 2);
}

#[test]
fn view_hides_opponent_cards() {
    let game = Game::new(3, 11).unwrap();
    let view = project(&game, PlayerId(0));
    let json = serde_json::to_string(&view).unwrap();
    for role in game.players[1].hidden_roles() {
        let needle = format!("\"{}\"", role.as_str());
        let own = view
            .private
            .cards
            .iter()
            .any(|r| r.as_str() == role.as_str());
        if !own {
            assert!(
                !json.contains(&needle)
                    || view
                        .players
                        .iter()
                        .any(|p| p.revealed.iter().any(|r| r.as_str() == role.as_str())),
                "leaked {role:?} in {json}"
            );
        }
    }
    assert_eq!(view.private.cards.len(), 2);
    assert!(view.private.exchange_pool.is_none());
}

#[test]
fn out_of_turn_rejected() {
    let mut game = Game::new(2, 12).unwrap();
    let err = game
        .apply(
            PlayerId(1),
            Command::Act {
                action: Action::Income,
            },
        )
        .unwrap_err();
    assert_eq!(err, GameError::NotYourTurn);
}

#[test]
fn card_conservation_after_income() {
    let game = Game::new(4, 13).unwrap();
    let mut counts = [0u8; 5];
    for p in &game.players {
        for c in &p.cards {
            counts[role_idx(c.role)] += 1;
        }
    }
    for r in &game.deck {
        counts[role_idx(*r)] += 1;
    }
    assert_eq!(counts, [3, 3, 3, 3, 3]);
}

fn role_idx(role: Role) -> usize {
    match role {
        Role::Duke => 0,
        Role::Assassin => 1,
        Role::Captain => 2,
        Role::Ambassador => 3,
        Role::Contessa => 4,
    }
}

#[test]
fn coup_ends_two_player_game() {
    let mut game = Game::new(2, 14).unwrap();
    game.players[0].coins = 7;
    game.treasury = 41;
    game.apply(
        PlayerId(0),
        Command::Act {
            action: Action::Coup {
                target: PlayerId(1),
            },
        },
    )
    .unwrap();
    finish_losses(&mut game);
    game.players[0].coins = 7;
    if matches!(game.phase, Phase::AwaitAction { actor } if actor == PlayerId(0)) {
        game.apply(
            PlayerId(0),
            Command::Act {
                action: Action::Coup {
                    target: PlayerId(1),
                },
            },
        )
        .unwrap();
        finish_losses(&mut game);
    } else if matches!(game.phase, Phase::AwaitAction { actor } if actor == PlayerId(1)) {
        game.apply(
            PlayerId(1),
            Command::Act {
                action: Action::Income,
            },
        )
        .unwrap();
        game.players[0].coins = 7;
        game.apply(
            PlayerId(0),
            Command::Act {
                action: Action::Coup {
                    target: PlayerId(1),
                },
            },
        )
        .unwrap();
        finish_losses(&mut game);
    }
    assert!(matches!(game.phase, Phase::GameOver { winner } if winner == PlayerId(0)));
}
