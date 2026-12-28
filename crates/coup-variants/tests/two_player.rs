use coup_variants::{
    apply, create_game, Command, Phase, PlayerId, Rng, RoomConfig, TwoPlayerSetup,
};

#[test]
fn official_draft_setup_keeps_one_chosen_card_and_three_court_cards() {
    let mut rng = Rng::seed(11);
    let mut state = create_game(
        RoomConfig::official_two_player(),
        2,
        PlayerId::new(0).unwrap(),
        &mut rng,
    )
    .unwrap();
    assert_eq!(
        state.config.two_player_setup(),
        TwoPlayerSetup::OfficialDraft
    );
    assert_eq!(state.players[0].coins.get(), 1);
    assert_eq!(state.players[1].coins.get(), 2);
    match &state.phase {
        Phase::Draft(draft) => {
            assert_eq!(draft.sets.len(), 2);
            assert_eq!(draft.sets[0].len(), 5);
            assert_eq!(draft.sets[1].len(), 5);
            assert_eq!(draft.third.len(), 5);
        }
        other => panic!("expected draft, got {other:?}"),
    }

    let first_pick = match &state.phase {
        Phase::Draft(draft) => draft.sets[0][2],
        _ => unreachable!(),
    };
    state = apply(
        &state,
        PlayerId::new(0).unwrap(),
        Command::DraftPick { index: 2 },
        &mut rng,
    )
    .unwrap();
    state = apply(
        &state,
        PlayerId::new(1).unwrap(),
        Command::DraftPick { index: 0 },
        &mut rng,
    )
    .unwrap();

    assert!(matches!(state.phase, Phase::AwaitAction { .. }));
    assert_eq!(state.players[0].influences.len(), 2);
    assert_eq!(state.players[1].influences.len(), 2);
    assert!(state.players[0]
        .influences
        .iter()
        .any(|card| card.id == first_pick.id));
    assert_eq!(state.deck.len(), 3);
    assert_eq!(state.removed.len(), 8);
    assert_eq!(state.all_cards().len(), 15);
}

#[test]
fn official_draft_is_rejected_for_three_players() {
    let mut rng = Rng::seed(12);
    let err = create_game(
        RoomConfig::official_two_player(),
        3,
        PlayerId::new(0).unwrap(),
        &mut rng,
    )
    .unwrap_err();
    assert!(matches!(
        err,
        coup_variants::SetupError::Config(coup_variants::ConfigError::DraftRequiresTwoPlayers)
    ));
}

#[test]
fn standard_two_player_does_not_use_the_draft() {
    let mut rng = Rng::seed(13);
    let state = create_game(
        RoomConfig::standard(),
        2,
        PlayerId::new(0).unwrap(),
        &mut rng,
    )
    .unwrap();
    assert!(matches!(state.phase, Phase::AwaitAction { .. }));
    assert!(state.removed.is_empty());
}
