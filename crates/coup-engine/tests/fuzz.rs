use coup_engine::{
    apply, check_invariants, create_game, create_rng, hidden_card_ids_for_viewer, legal_moves,
    project_state_for_player, ApplyResult, CreateGameInput, Phase, Rng,
};

fn games() -> u32 {
    if cfg!(debug_assertions) {
        2_000
    } else {
        100_000
    }
}

#[test]
fn fuzz_random_games_hold_invariants_and_hide_cards() {
    let total = games();
    let mut finished = 0u32;
    let mut transitions = 0u64;
    for seed in 1..=total {
        let count = 2 + (seed as usize % 5);
        let ids: Vec<String> = (0..count).map(|i| format!("P{i}")).collect();
        let mut rng = create_rng(seed.wrapping_mul(9973));
        let mut state = create_game(
            CreateGameInput {
                player_ids: &ids,
                starting_player_id: Some(&ids[0]),
                bank: None,
            },
            &mut rng,
        )
        .unwrap();
        for step in 0..400 {
            if let Some(failure) = check_invariants(&state) {
                panic!("seed {seed} step {step}: {} {}", failure.code, failure.message);
            }
            for id in &ids {
                let view = project_state_for_player(&state, id);
                let raw = format!("{view:?}");
                for hidden in hidden_card_ids_for_viewer(&state, id) {
                    let quoted = format!("\"{hidden}\"");
                    assert!(
                        !raw.contains(&quoted),
                        "seed {seed} leaked {hidden} to {id}"
                    );
                }
            }
            if matches!(state.phase, Phase::GameOver { .. }) {
                finished += 1;
                break;
            }
            let moves = legal_moves(&state);
            assert!(!moves.is_empty(), "deadlock seed {seed}");
            let pick = (rng.next() * moves.len() as f64).floor() as usize;
            let mv = &moves[pick.min(moves.len() - 1)];
            match apply(&state, &mv.player_id, &mv.command, &mut rng) {
                ApplyResult::Ok(next) => {
                    state = next;
                    transitions += 1;
                }
                ApplyResult::Err(err) => panic!(
                    "legal move rejected seed {seed}: {} {}",
                    err.code.as_str(),
                    err.message
                ),
            }
        }
        if !matches!(state.phase, Phase::GameOver { .. }) {
            panic!("seed {seed} did not finish");
        }
    }
    assert_eq!(finished, total);
    eprintln!("fuzz games={total} finished={finished} transitions={transitions}");
}
