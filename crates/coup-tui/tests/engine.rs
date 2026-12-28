use coup_tui::engine::{
    apply, check_invariants, create_game, legal_commands, Command, Phase, Role, SeedRng,
};
use coup_tui::protocol::SeatRole;
use coup_tui::session::LocalTable;
use coup_tui::view::{hidden_card_ids, project, SeatInfo};

fn ids(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_string()).collect()
}

#[test]
fn two_player_start_gives_the_opener_one_coin() {
    let mut rng = SeedRng::new(11);
    let game = create_game(&ids(&["a", "b"]), &mut rng).unwrap();
    assert_eq!(game.players[0].coins, 1);
    assert_eq!(game.players[1].coins, 2);
    check_invariants(&game).unwrap();
}

#[test]
fn income_adds_one_coin_and_passes_the_turn() {
    let mut rng = SeedRng::new(3);
    let game = create_game(&ids(&["a", "b", "c"]), &mut rng).unwrap();
    let next = apply(&game, "a", &Command::Income, &mut rng).unwrap();
    assert_eq!(next.players[0].coins, 3);
    assert_eq!(next.actor, "b");
    check_invariants(&next).unwrap();
}

#[test]
fn tax_opens_a_challenge_window() {
    let mut rng = SeedRng::new(5);
    let game = create_game(&ids(&["a", "b"]), &mut rng).unwrap();
    let next = apply(&game, "a", &Command::Tax, &mut rng).unwrap();
    match next.phase {
        Phase::AwaitActionChallenge { claimed_role, .. } => {
            assert_eq!(claimed_role, Role::Duke);
        }
        other => panic!("expected challenge window, got {other:?}"),
    }
    let legal = legal_commands(&next, "b");
    assert!(legal.contains(&Command::Challenge));
    assert!(legal.contains(&Command::Pass));
}

#[test]
fn projection_hides_opponent_cards_and_the_court() {
    let mut rng = SeedRng::new(9);
    let game = create_game(&ids(&["a", "b"]), &mut rng).unwrap();
    let seats = vec![
        SeatInfo {
            id: "a".into(),
            name: "Aamir".into(),
            connected: true,
            bot: false,
        },
        SeatInfo {
            id: "b".into(),
            name: "Mira".into(),
            connected: true,
            bot: false,
        },
    ];
    let snapshot = project(coup_tui::view::ViewRequest {
        room_code: "ABCD",
        host_id: "a",
        started: true,
        seats: &seats,
        game: Some(&game),
        log: &["The coup begins.".into()],
        viewer_id: Some("a"),
        role: SeatRole::Player,
    });
    let raw = serde_json::to_string(&snapshot).unwrap();
    for hidden in hidden_card_ids(&game, Some("a")) {
        assert!(
            !raw.contains(&format!("\"{hidden}\"")),
            "leaked hidden card {hidden}"
        );
    }
    assert_eq!(snapshot.you.unwrap().cards.len(), 2);
    assert_eq!(snapshot.players[1].influence_count, 2);
}

#[test]
fn offline_bot_table_reaches_a_winner() {
    let mut table = LocalTable::offline("Aamir", 3, 21).unwrap();
    for _ in 0..800 {
        let snapshot = table.snapshot();
        if snapshot.phase_kind == "gameOver" {
            assert!(snapshot.winner_id.is_some());
            return;
        }
        let Some(command) = snapshot.legal.first().cloned() else {
            panic!("human had no legal move in phase {}", snapshot.phase_kind);
        };
        table.apply_human(command).unwrap();
    }
    panic!("offline game did not finish");
}
