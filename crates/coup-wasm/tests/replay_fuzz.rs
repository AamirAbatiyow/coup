use coup_wasm::{
    apply, check_invariants, create_game, legal_moves, view_from_state, ApplyResult, Command, Phase,
};

fn choose(seed: &mut u32, max: usize) -> usize {
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    (*seed as usize) % max
}

#[test]
fn seeded_random_games_keep_invariants_and_replay() {
    for game_index in 0..40u32 {
        let player_count = 2 + (game_index as usize % 5);
        let ids: Vec<String> = (0..player_count).map(|i| format!("p{i}")).collect();
        let mut state = create_game(&ids, 1000 + game_index, None, None).unwrap();
        check_invariants(&state).unwrap();
        let mut log: Vec<(String, Command)> = Vec::new();
        let mut picker = 50 + game_index;
        for _step in 0..80 {
            if matches!(state.phase, Phase::GameOver { .. }) {
                break;
            }
            let moves = legal_moves(&view_from_state(&state)).unwrap();
            assert!(!moves.is_empty(), "deadlock at game {game_index}");
            let chosen = moves[choose(&mut picker, moves.len())].clone();
            match apply(&state, &chosen.player_id, &chosen.command) {
                ApplyResult::Ok(next) => {
                    check_invariants(&next).unwrap();
                    log.push((chosen.player_id.0.clone(), chosen.command.clone()));
                    state = next;
                }
                ApplyResult::Err(error) => {
                    panic!("legal move rejected in game {game_index}: {error:?} {chosen:?}")
                }
            }
        }

        let mut replay = create_game(&ids, 1000 + game_index, None, None).unwrap();
        for (player, command) in log {
            match apply(&replay, &coup_wasm::PlayerId(player), &command) {
                ApplyResult::Ok(next) => replay = next,
                ApplyResult::Err(error) => panic!("replay diverged: {error:?}"),
            }
        }
        assert_eq!(replay, state);
    }
}
