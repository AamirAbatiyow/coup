//! Release throughput bench for full-game rollouts and transitions.

use coup_bitpack::{
    packed_bit_count, packed_state_size, play_fast, work_state_size, PackedState, DEFAULT_STEP_CAP,
};
use std::env;
use std::hint::black_box;
use std::time::Instant;

fn main() {
    let games: u32 = env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(200_000);
    let transition_steps: u32 = env::args()
        .nth(2)
        .and_then(|s| s.parse().ok())
        .unwrap_or(5_000_000);

    // Warmup.
    for i in 0..2_000u32 {
        black_box(play_fast(2 + (i % 5) as u8, i as u64 + 1, DEFAULT_STEP_CAP));
    }

    let start = Instant::now();
    let mut transitions = 0u64;
    let mut finished = 0u32;
    for i in 0..games {
        let n = 2 + (i % 5) as u8;
        let result = play_fast(n, 0xA5A5_0000 + i as u64, DEFAULT_STEP_CAP);
        transitions += result.transitions as u64;
        if result.finished {
            finished += 1;
        }
        black_box(result);
    }
    let rollout_secs = start.elapsed().as_secs_f64();

    let mut state = PackedState::new_game(4, 42).expect("deal");
    let mut applied = 0u32;
    let t0 = Instant::now();
    while applied < transition_steps {
        if state.is_over() {
            state = PackedState::new_game(4, 1000 + applied as u64).expect("deal");
        }
        let moves = state.legal_moves();
        let mv = moves.as_slice()[applied as usize % moves.len()];
        state = state.apply(mv).expect("legal apply");
        applied += 1;
        black_box(state);
    }
    let trans_secs = t0.elapsed().as_secs_f64();

    println!("coup-bitpack bench");
    println!("packed_state_bytes={}", packed_state_size());
    println!("work_state_bytes={}", work_state_size());
    println!("packed_bits={}", packed_bit_count());
    println!("rollout_games={games}");
    println!("rollout_finished={finished}");
    println!("rollout_transitions={transitions}");
    println!("rollout_elapsed_ms={:.3}", rollout_secs * 1000.0);
    println!("rollouts_per_sec={:.1}", games as f64 / rollout_secs);
    println!(
        "rollout_transitions_per_sec={:.1}",
        transitions as f64 / rollout_secs
    );
    println!("api_transitions={applied}");
    println!("api_elapsed_ms={:.3}", trans_secs * 1000.0);
    println!("api_transitions_per_sec={:.1}", applied as f64 / trans_secs);
}
