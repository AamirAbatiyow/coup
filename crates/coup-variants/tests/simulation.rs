use coup_variants::{
    simulate_game, simulate_many, Coins, CoupRules, RoomConfig, StartingCoins, TimerMillis, Timers,
};

fn suite() -> Vec<(RoomConfig, usize)> {
    let timed = RoomConfig::standard().with_timers(Timers {
        turn: TimerMillis::new(20_000),
        response: TimerMillis::new(7_000),
    });
    let custom = RoomConfig::standard()
        .with_starting_coins(StartingCoins::Uniform(Coins::new(3)))
        .unwrap()
        .with_coup(CoupRules {
            cost: Coins::new(6),
            mandatory_at: Coins::new(9),
        })
        .unwrap();
    let inquisitor_draft =
        RoomConfig::official_two_player().with_court(coup_variants::CourtRoles::Inquisitor);
    vec![
        (RoomConfig::standard(), 2),
        (RoomConfig::standard(), 3),
        (RoomConfig::standard(), 4),
        (RoomConfig::standard(), 5),
        (RoomConfig::standard(), 6),
        (RoomConfig::official_two_player(), 2),
        (RoomConfig::inquisitor(), 2),
        (RoomConfig::inquisitor(), 4),
        (RoomConfig::inquisitor(), 6),
        (inquisitor_draft, 2),
        (timed, 4),
        (custom, 5),
    ]
}

#[test]
fn ten_thousand_games_hold_card_coin_and_deadlock_invariants() {
    let report = simulate_many(&suite(), 10_000, 1_000).expect("simulation suite");
    assert_eq!(report.games, 10_000);
    assert_eq!(report.finished, 10_000);
    assert!(report.commands > 10_000);
}

#[test]
fn standard_mode_games_never_deal_inquisitor_cards() {
    for seed in 0..200 {
        let mut rng = coup_variants::Rng::seed(seed);
        let state = coup_variants::create_game(
            RoomConfig::standard(),
            2 + (seed as usize % 5),
            coup_variants::PlayerId::new(0).unwrap(),
            &mut rng,
        )
        .unwrap();
        assert!(state
            .all_cards()
            .iter()
            .all(|card| card.role != coup_variants::Role::Inquisitor));
        simulate_game(
            RoomConfig::standard(),
            2 + (seed as usize % 5),
            50_000 + seed,
            8_000,
        )
        .unwrap();
    }
}
