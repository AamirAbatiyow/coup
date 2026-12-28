use coup_variants::{
    create_game, timeout_command, Coins, Command, ConfigError, CoupRules, PlayerId, RawRoomConfig,
    Rng, RoomConfig, StartingCoins, TimerMillis, Timers, TwoPlayerSetup,
};

#[test]
fn parse_defaults_to_standard() {
    let config = RoomConfig::parse(RawRoomConfig::default()).unwrap();
    assert_eq!(config, RoomConfig::standard());
}

#[test]
fn parse_inquisitor_and_draft() {
    let config = RoomConfig::parse(RawRoomConfig {
        ruleset: Some("inquisitor".into()),
        two_player_setup: Some("draft".into()),
        coup_cost: Some(5),
        coup_mandatory_at: Some(8),
        turn_timer_ms: Some(30_000),
        response_timer_ms: Some(10_000),
        starting_coins: Some(3),
        ..RawRoomConfig::default()
    })
    .unwrap();
    assert_eq!(config.court().as_str(), "inquisitor");
    assert_eq!(config.two_player_setup(), TwoPlayerSetup::OfficialDraft);
    assert_eq!(config.coup().cost.get(), 5);
    assert_eq!(config.coup().mandatory_at.get(), 8);
    assert_eq!(config.timers().turn.unwrap().get(), 30_000);
    assert_eq!(
        config.starting_coins(),
        StartingCoins::Uniform(Coins::new(3))
    );
}

#[test]
fn parse_rejects_mandatory_below_cost() {
    let err = RoomConfig::parse(RawRoomConfig {
        coup_cost: Some(7),
        coup_mandatory_at: Some(6),
        ..RawRoomConfig::default()
    })
    .unwrap_err();
    assert_eq!(err, ConfigError::MandatoryCoupBelowCost);
}

#[test]
fn parse_rejects_zero_timer() {
    let err = RoomConfig::parse(RawRoomConfig {
        turn_timer_ms: Some(0),
        ..RawRoomConfig::default()
    })
    .unwrap_err();
    assert_eq!(err, ConfigError::TimerZero);
}

#[test]
fn custom_coup_threshold_forces_coup() {
    let config = RoomConfig::standard()
        .with_coup(CoupRules {
            cost: Coins::new(4),
            mandatory_at: Coins::new(4),
        })
        .unwrap()
        .with_starting_coins(StartingCoins::Uniform(Coins::new(4)))
        .unwrap();
    let mut rng = Rng::seed(31);
    let state = create_game(config, 3, PlayerId::new(0).unwrap(), &mut rng).unwrap();
    let commands: Vec<_> = coup_variants::legal_moves(&state)
        .into_iter()
        .map(|mv| mv.command)
        .collect();
    assert!(commands
        .iter()
        .all(|command| matches!(command, Command::Coup { .. })));
    assert!(!commands.contains(&Command::Income));
}

#[test]
fn timeout_income_is_legal_on_a_fresh_turn() {
    let mut rng = Rng::seed(32);
    let config = RoomConfig::standard().with_timers(Timers {
        turn: TimerMillis::new(15_000),
        response: TimerMillis::new(8_000),
    });
    let state = create_game(config, 3, PlayerId::new(0).unwrap(), &mut rng).unwrap();
    let command = timeout_command(&state, PlayerId::new(0).unwrap()).unwrap();
    assert_eq!(command, Command::Income);
}
