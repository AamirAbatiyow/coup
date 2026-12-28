use coup_variants::{
    apply, create_game, legal_moves, Command, CourtRoles, Phase, PlayerId, Rng, Role, RoomConfig,
};

fn inquisitor_game(seed: u64) -> (coup_variants::GameState, Rng) {
    let mut rng = Rng::seed(seed);
    let state = create_game(
        RoomConfig::inquisitor(),
        3,
        PlayerId::new(0).unwrap(),
        &mut rng,
    )
    .unwrap();
    (state, rng)
}

fn pass_challenge(state: &mut coup_variants::GameState, rng: &mut Rng) {
    while let Phase::AwaitActionChallenge { pending, .. } = &state.phase {
        let player = pending[0];
        *state = apply(state, player, Command::Pass, rng).unwrap();
    }
}

#[test]
fn inquisitor_court_replaces_ambassador() {
    let (state, _) = inquisitor_game(21);
    assert_eq!(state.config.court(), CourtRoles::Inquisitor);
    let cards = state.all_cards();
    assert_eq!(
        cards
            .iter()
            .filter(|card| card.role == Role::Inquisitor)
            .count(),
        3
    );
    assert_eq!(
        cards
            .iter()
            .filter(|card| card.role == Role::Ambassador)
            .count(),
        0
    );
}

#[test]
fn inquisitor_actions_replace_ambassador_exchange() {
    let (state, _) = inquisitor_game(22);
    let commands: Vec<_> = legal_moves(&state)
        .into_iter()
        .map(|mv| mv.command)
        .collect();
    assert!(!commands.contains(&Command::Exchange));
    assert!(commands.contains(&Command::InquisitorExchange));
    assert!(commands
        .iter()
        .any(|command| matches!(command, Command::Examine { .. })));
}

#[test]
fn inquisitor_exchange_draws_one_card() {
    let (mut state, mut rng) = inquisitor_game(23);
    let actor = PlayerId::new(0).unwrap();
    state = apply(&state, actor, Command::InquisitorExchange, &mut rng).unwrap();
    pass_challenge(&mut state, &mut rng);
    match &state.phase {
        Phase::AwaitInquisitorExchange { drawn, .. } => {
            assert_eq!(state.pending.len(), 1);
            assert_eq!(drawn.role, state.pending[0].role);
        }
        other => panic!("expected inquisitor exchange, got {other:?}"),
    }
    let keep_ids: Vec<_> = {
        let moves = legal_moves(&state);
        match &moves[0].command {
            Command::ReturnCards { card_ids } => card_ids.clone(),
            other => panic!("expected return, got {other:?}"),
        }
    };
    state = apply(
        &state,
        actor,
        Command::ReturnCards { card_ids: keep_ids },
        &mut rng,
    )
    .unwrap();
    assert_eq!(state.players[0].influences.len(), 2);
    assert!(state.pending.is_empty());
}

#[test]
fn examine_can_force_a_swap() {
    let (mut state, mut rng) = inquisitor_game(24);
    let actor = PlayerId::new(0).unwrap();
    let target = PlayerId::new(1).unwrap();
    let before = state.players[1].influences.clone();
    state = apply(&state, actor, Command::Examine { target }, &mut rng).unwrap();
    pass_challenge(&mut state, &mut rng);
    assert!(matches!(state.phase, Phase::AwaitExamineShow { .. }));
    state = apply(
        &state,
        target,
        Command::ShowInfluence { influence_index: 0 },
        &mut rng,
    )
    .unwrap();
    let shown = match &state.phase {
        Phase::AwaitExamineDecision { shown, .. } => *shown,
        other => panic!("expected examine decision, got {other:?}"),
    };
    assert_eq!(shown.id, before[0].id);
    state = apply(&state, actor, Command::ExamineForceSwap, &mut rng).unwrap();
    assert!(!state.players[1]
        .influences
        .iter()
        .any(|card| card.id == shown.id));
    assert_eq!(state.players[1].influences.len(), 2);
}

#[test]
fn steal_is_blocked_by_inquisitor_not_ambassador() {
    let (state, _) = inquisitor_game(25);
    assert_eq!(
        state.config.court().steal_block_roles(),
        &[Role::Captain, Role::Inquisitor]
    );
}
