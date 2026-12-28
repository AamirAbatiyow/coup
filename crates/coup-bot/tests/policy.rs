use coup_bot::{act, Difficulty};
use coup_engine::{
    apply, create_game, create_rng, legal_moves_for_player, ApplyResult, CreateGameInput, Phase,
    Rng,
};

#[test]
fn bots_only_choose_legal_public_moves() {
    let ids = vec!["A".into(), "B".into(), "C".into()];
    let mut rng = create_rng(42);
    let mut state = create_game(
        CreateGameInput {
            player_ids: &ids,
            starting_player_id: Some("A"),
            bank: None,
        },
        &mut rng,
    )
    .unwrap();
    for step in 0..80 {
        if matches!(state.phase, Phase::GameOver { .. }) {
            break;
        }
        let movers = coup_engine::legal_moves(&state);
        let actor = movers[0].player_id.clone();
        let difficulty = Difficulty::cycle(step);
        let command = act(difficulty, &state, &actor, 1000 + step as u64).expect("bot command");
        let legal = legal_moves_for_player(&state, &actor);
        assert!(legal.contains(&command), "illegal {command:?}");
        match apply(&state, &actor, &command, &mut rng) {
            ApplyResult::Ok(next) => state = next,
            ApplyResult::Err(err) => panic!("{} {}", err.code.as_str(), err.message),
        }
    }
}

#[test]
fn shark_beats_or_matches_random_over_short_series() {
    let mut shark_wins = 0;
    let games = 40;
    for seed in 1..=games {
        let ids = vec!["S".into(), "R".into()];
        let mut rng = create_rng(seed * 17);
        let mut state = create_game(
            CreateGameInput {
                player_ids: &ids,
                starting_player_id: Some("S"),
                bank: None,
            },
            &mut rng,
        )
        .unwrap();
        for _ in 0..300 {
            if let Phase::GameOver { winner } = &state.phase {
                if winner == "S" {
                    shark_wins += 1;
                }
                break;
            }
            let movers = coup_engine::legal_moves(&state);
            let actor = movers[0].player_id.clone();
            let command = if actor == "S" {
                act(Difficulty::Shark, &state, &actor, seed as u64 * 91).unwrap()
            } else {
                let legal = legal_moves_for_player(&state, &actor);
                legal[(rng.next() * legal.len() as f64).floor() as usize % legal.len()].clone()
            };
            match apply(&state, &actor, &command, &mut rng) {
                ApplyResult::Ok(next) => state = next,
                ApplyResult::Err(_) => {
                    let legal = legal_moves_for_player(&state, &actor);
                    if legal.is_empty() {
                        break;
                    }
                    if let ApplyResult::Ok(next) = apply(&state, &actor, &legal[0], &mut rng) {
                        state = next;
                    } else {
                        break;
                    }
                }
            }
        }
    }
    assert!(
        shark_wins >= games / 2,
        "shark won {shark_wins} of {games}"
    );
}
