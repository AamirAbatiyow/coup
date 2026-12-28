use coup_variants::{
    apply, create_game, legal_moves, standard_fingerprint, Command, CourtRoles, PlayerId, Rng,
    Role, RoomConfig, StartingCoins, TwoPlayerSetup,
};

fn start(config: RoomConfig, n: usize, seed: u64) -> (coup_variants::GameState, Rng) {
    let mut rng = Rng::seed(seed);
    let state = create_game(config, n, PlayerId::new(0).unwrap(), &mut rng).unwrap();
    (state, rng)
}

#[test]
fn standard_fingerprint_is_frozen() {
    let fp = standard_fingerprint();
    assert_eq!(fp.court, CourtRoles::Ambassador);
    assert_eq!(fp.two_player_setup, TwoPlayerSetup::Deal);
    assert_eq!(fp.starting_coins, StartingCoins::Official);
    assert_eq!(fp.coup_cost.get(), 7);
    assert_eq!(fp.coup_mandatory_at.get(), 10);
    assert_eq!(fp.bank.get(), 50);
    assert!(fp.turn_timer.is_none());
    assert!(fp.response_timer.is_none());
    assert_eq!(fp.steal_block_roles, &[Role::Captain, Role::Ambassador]);
    assert_eq!(fp.exchange_draw, 2);
    assert!(!fp.examine_available);
}

#[test]
fn standard_three_player_setup_matches_published_rules() {
    let (state, _) = start(RoomConfig::standard(), 3, 1);
    assert_eq!(state.players.len(), 3);
    for player in &state.players {
        assert_eq!(player.coins.get(), 2);
        assert_eq!(player.influences.len(), 2);
    }
    assert_eq!(state.deck.len(), 9);
    assert_eq!(state.treasury.get(), 44);
    assert!(state
        .all_cards()
        .iter()
        .all(|card| card.role != Role::Inquisitor));
    assert_eq!(
        state
            .all_cards()
            .iter()
            .filter(|card| card.role == Role::Ambassador)
            .count(),
        3
    );
}

#[test]
fn standard_two_player_gives_starting_player_one_coin() {
    let (state, _) = start(RoomConfig::standard(), 2, 2);
    assert_eq!(state.players[0].coins.get(), 1);
    assert_eq!(state.players[1].coins.get(), 2);
    assert_eq!(state.deck.len(), 11);
    assert!(state.removed.is_empty());
}

#[test]
fn standard_legal_actions_exclude_inquisitor_moves() {
    let (state, _) = start(RoomConfig::standard(), 4, 3);
    let commands: Vec<_> = legal_moves(&state)
        .into_iter()
        .map(|mv| mv.command)
        .collect();
    assert!(commands.contains(&Command::Exchange));
    assert!(!commands.iter().any(|command| matches!(
        command,
        Command::InquisitorExchange | Command::Examine { .. }
    )));
}

#[test]
fn standard_exchange_draws_two_cards() {
    let (mut state, mut rng) = start(RoomConfig::standard(), 3, 4);
    let actor = PlayerId::new(0).unwrap();
    state = apply(&state, actor, Command::Exchange, &mut rng).unwrap();
    loop {
        match &state.phase {
            coup_variants::Phase::AwaitActionChallenge { pending, .. } => {
                let player = pending[0];
                state = apply(&state, player, Command::Pass, &mut rng).unwrap();
            }
            coup_variants::Phase::AwaitAmbassadorExchange { drawn, .. } => {
                assert_eq!(drawn.len(), 2);
                break;
            }
            other => panic!("unexpected phase {other:?}"),
        }
    }
}

#[test]
fn enabling_inquisitor_does_not_mutate_standard_preset() {
    let before = RoomConfig::standard();
    let _variant = RoomConfig::inquisitor();
    assert_eq!(before, RoomConfig::standard());
    assert_eq!(before.fingerprint(), standard_fingerprint());
}

#[test]
fn six_player_standard_deal_uses_three_court_cards() {
    let (state, _) = start(RoomConfig::standard(), 6, 5);
    assert_eq!(state.deck.len(), 3);
    assert_eq!(state.treasury.get(), 38);
}
