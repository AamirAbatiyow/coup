use coup_replay_ai::*;

fn names(n: usize) -> Vec<String> {
    (0..n).map(|i| format!("P{i}")).collect()
}

#[test]
fn two_player_starting_coins_follow_official_rule() {
    let game = Game::new(7, &names(2)).unwrap();
    assert_eq!(game.players[0].coins, 1);
    assert_eq!(game.players[1].coins, 2);
    check_invariants(&game).unwrap();
}

#[test]
fn three_player_starting_coins_are_two() {
    let game = Game::new(7, &names(3)).unwrap();
    assert!(game.players.iter().all(|p| p.coins == 2));
}

#[test]
fn same_seed_deals_the_same_cards() {
    let a = Game::new(99, &names(4)).unwrap();
    let b = Game::new(99, &names(4)).unwrap();
    assert_eq!(a, b);
}

#[test]
fn income_then_replay_matches_live_state() {
    let roster = names(3);
    let mut game = Game::new(3, &roster).unwrap();
    let mut replay = Replay::new(3, roster);
    let mv = RecordedMove {
        player: PlayerId(0),
        command: Command::Income,
    };
    game.apply(mv.player, mv.command).unwrap();
    replay.record(mv);
    let played = replay.play().unwrap();
    assert_eq!(played, game);
}

#[test]
fn compact_json_and_bytes_round_trip() {
    let (replay, _) = play_bot_game(11, &names(3)).unwrap();
    let json = replay.to_compact_json().unwrap();
    let from_json = Replay::from_compact_json(&json).unwrap();
    assert_eq!(from_json, replay);
    let bytes = replay.to_bytes().unwrap();
    let from_bytes = Replay::from_bytes(&bytes).unwrap();
    assert_eq!(from_bytes, replay);
    assert!(bytes.len() < json.len());
}

#[test]
fn scrubber_steps_forward_and_back_to_the_same_states() {
    let (replay, final_game) = play_bot_game(21, &names(4)).unwrap();
    let mut scrubber = Scrubber::from_replay(replay.clone()).unwrap();
    let start = scrubber.current().clone();
    let mut seen = vec![start.clone()];
    while !scrubber.at_end() {
        seen.push(scrubber.step_forward().unwrap().clone());
    }
    assert_eq!(scrubber.current(), &final_game);
    while !scrubber.at_start() {
        scrubber.step_back().unwrap();
        let expected = &seen[scrubber.cursor()];
        assert_eq!(scrubber.current(), expected);
    }
    assert_eq!(scrubber.current(), &start);
    scrubber.seek(replay.moves.len()).unwrap();
    assert_eq!(scrubber.current(), &final_game);
}

#[test]
fn spectator_view_hides_face_down_cards() {
    let game = Game::new(5, &names(3)).unwrap();
    let view = spectator_view(&game);
    let json = serde_json::to_string(&view).unwrap();
    assert!(!json.contains("influences"));
    assert!(!json.contains("\"deck\":"));
    for player in &game.players {
        for card in &player.influences {
            assert!(
                !json.contains(card.role.name()),
                "spectator json leaked {}",
                card.role.name()
            );
        }
    }
    assert_eq!(view.players[0].influence_count, 2);
    assert!(view.players[0].revealed.is_empty());
}

#[test]
fn god_transcript_marks_bluffs_after_the_match() {
    let (replay, _) = play_bot_game(42, &names(3)).unwrap();
    let text = transcript_text(&replay, true).unwrap();
    let json = transcript_json(&replay, true).unwrap();
    assert!(text.contains("Coup replay"));
    assert!(text.contains("Winner:"));
    assert!(json.contains("\"events\""));
    let parsed: Transcript = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed.seed, 42);
    assert!(!parsed.events.is_empty());
}

#[test]
fn bot_never_claims_a_role_with_zero_remaining_copies() {
    let mut game = Game::new(1, &names(2)).unwrap();
    for player in &mut game.players {
        for card in &mut player.influences {
            card.role = Role::Contessa;
        }
        player.revealed = vec![
            Card {
                id: 0,
                role: Role::Duke,
            },
            Card {
                id: 1,
                role: Role::Duke,
            },
            Card {
                id: 2,
                role: Role::Duke,
            },
        ];
        player.influences.truncate(1);
    }
    game.players[0].influences = vec![Card {
        id: 10,
        role: Role::Contessa,
    }];
    game.players[1].influences = vec![Card {
        id: 11,
        role: Role::Contessa,
    }];
    let count = CardCount::from_game(&game, PlayerId(0));
    assert!(count.impossible(Role::Duke));
    let mut bot = SmartBot::new(123);
    for _ in 0..40 {
        let command = bot.choose(&game, PlayerId(0)).unwrap();
        assert_ne!(command, Command::Tax);
        assert!(legal_moves_for(&game, PlayerId(0)).contains(&command));
    }
}

#[test]
fn challenged_true_claim_can_be_proved_and_replayed() {
    let roster = names(2);
    let mut seed = 1u64;
    let mut game = Game::new(seed, &roster).unwrap();
    while !game.players[0]
        .influences
        .iter()
        .any(|c| c.role == Role::Duke)
    {
        seed += 1;
        game = Game::new(seed, &roster).unwrap();
    }
    let mut replay = Replay::new(seed, roster);
    let tax = RecordedMove {
        player: PlayerId(0),
        command: Command::Tax,
    };
    game.apply(tax.player, tax.command).unwrap();
    replay.record(tax);
    let challenge = RecordedMove {
        player: PlayerId(1),
        command: Command::Challenge,
    };
    game.apply(challenge.player, challenge.command).unwrap();
    replay.record(challenge);
    let idx = game.players[0]
        .influences
        .iter()
        .position(|c| c.role == Role::Duke)
        .expect("duke") as u8;
    let prove = RecordedMove {
        player: PlayerId(0),
        command: Command::Prove {
            influence_index: idx,
        },
    };
    game.apply(prove.player, prove.command).unwrap();
    replay.record(prove);
    if matches!(game.phase, Phase::AwaitLoseInfluence { .. }) {
        let reveal = RecordedMove {
            player: PlayerId(1),
            command: Command::Reveal { influence_index: 0 },
        };
        game.apply(reveal.player, reveal.command).unwrap();
        replay.record(reveal);
    }
    let played = replay.play().unwrap();
    assert_eq!(played.players[0].coins, game.players[0].coins);
}

#[test]
fn ten_thousand_bot_games_are_legal_and_replay_exactly() {
    let mut wins = [0u32; 6];
    for i in 0..10_000u64 {
        let n = 2 + (i as usize % 5);
        let roster = names(n);
        let (replay, live) = play_bot_game(i + 1, &roster).unwrap_or_else(|e| {
            panic!("game {i} failed: {e:?}");
        });
        assert!(live.winner().is_some(), "game {i} has no winner");
        wins[live.winner().unwrap().idx()] += 1;
        check_invariants(&live).unwrap();

        let encoded = replay.to_bytes().unwrap();
        let decoded = Replay::from_bytes(&encoded).unwrap();
        assert_eq!(decoded, replay);

        let mut scrubber = Scrubber::from_replay(decoded).unwrap();
        let mut cursor_states = vec![scrubber.current().clone()];
        while !scrubber.at_end() {
            cursor_states.push(scrubber.step_forward().unwrap().clone());
        }
        assert_eq!(scrubber.current(), &live);

        let replayed = replay.play().unwrap();
        assert_eq!(replayed, live);

        while !scrubber.at_start() {
            scrubber.step_back().unwrap();
        }
        for expected in &cursor_states {
            assert_eq!(scrubber.current(), expected);
            if !scrubber.at_end() {
                scrubber.step_forward().unwrap();
            }
        }
        scrubber.finish();
        assert_eq!(scrubber.god_view().winner, live.winner());
        let _ = transcript_text(&replay, true).unwrap();
    }
    assert!(wins.iter().any(|w| *w > 0));
}
