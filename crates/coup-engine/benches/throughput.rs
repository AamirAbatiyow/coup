use std::time::Instant;

use coup_engine::{apply, legal_commands, new_game, project_for_player, PlayerId};
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};

fn main() {
    let mut rng = SmallRng::seed_from_u64(0xC0FFEE);
    let warmup_games = 2_000u32;
    play_games(warmup_games, &mut rng, false);

    let mut samples = [0f64; 5];
    for sample in &mut samples {
        let start = Instant::now();
        let stats = play_games(20_000, &mut rng, true);
        let secs = start.elapsed().as_secs_f64();
        *sample = stats.transitions as f64 / secs;
        println!(
            "games={} transitions={} secs={:.3} transitions_per_sec={:.0} errors={}",
            stats.games, stats.transitions, secs, *sample, stats.errors
        );
    }
    samples.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!(
        "median_transitions_per_sec={:.0} min={:.0} max={:.0}",
        samples[2], samples[0], samples[4]
    );
}

struct Stats {
    games: u32,
    transitions: u64,
    errors: u64,
}

fn play_games(games: u32, rng: &mut SmallRng, project: bool) -> Stats {
    let mut transitions = 0u64;
    let mut errors = 0u64;
    for game in 0..games {
        let players = 2 + (game % 5) as u8;
        let mut state = new_game(players, rng).expect("deal");
        let mut steps = 0u32;
        while coup_engine::winner(&state).is_none() {
            let mut actors = [PlayerId::from_index(0); 6];
            let mut actor_count = 0usize;
            for i in 0..players {
                let id = PlayerId::from_index(i);
                if !legal_commands(&state, id).is_empty() {
                    actors[actor_count] = id;
                    actor_count += 1;
                }
            }
            if actor_count == 0 {
                errors += 1;
                break;
            }
            let actor = actors[rng.gen_range(0..actor_count)];
            let moves = legal_commands(&state, actor);
            let command = moves.as_slice()[rng.gen_range(0..moves.len as usize)];
            match apply(&state, actor, command, rng) {
                Ok(next) => {
                    state = next;
                    transitions += 1;
                    if project {
                        for i in 0..players {
                            let _ = project_for_player(&state, PlayerId::from_index(i));
                        }
                    }
                }
                Err(_) => {
                    errors += 1;
                    break;
                }
            }
            steps += 1;
            if steps > 10_000 {
                errors += 1;
                break;
            }
        }
    }
    Stats {
        games,
        transitions,
        errors,
    }
}
