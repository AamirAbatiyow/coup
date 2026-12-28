//! Verify 1,000,000 random games against standard Coup invariants.

use coup_bitpack::{packed_state_size, play_packed, work_state_size, DEFAULT_STEP_CAP};
use std::env;
use std::time::Instant;

fn main() {
    let games: u32 = env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(1_000_000);
    let start = Instant::now();
    let mut transitions = 0u64;
    let mut wins = 0u32;
    let mut by_players = [0u32; 7];

    for i in 0..games {
        let n = 2 + (i % 5) as u8;
        let seed = 0xC0FF_EE00_u64
            .wrapping_add(i as u64)
            .wrapping_mul(0x9E37_79B9);
        match play_packed(n, seed, DEFAULT_STEP_CAP) {
            Ok(result) => {
                transitions += result.transitions as u64;
                by_players[n as usize] += 1;
                if result.finished {
                    wins += 1;
                } else {
                    eprintln!(
                        "unfinished game i={i} n={n} seed={seed} transitions={}",
                        result.transitions
                    );
                    std::process::exit(2);
                }
            }
            Err(failure) => {
                eprintln!("invariant failure at game {i} n={n} seed={seed}: {failure:?}");
                std::process::exit(1);
            }
        }
        if games >= 100_000 && (i + 1) % 100_000 == 0 {
            eprintln!("progress {}/{}", i + 1, games);
        }
    }

    let elapsed = start.elapsed();
    let secs = elapsed.as_secs_f64();
    println!("coup-bitpack verify");
    println!("games={games}");
    println!("wins={wins}");
    println!("unfinished=0");
    println!("transitions={transitions}");
    println!("elapsed_ms={:.3}", secs * 1000.0);
    println!("games_per_sec={:.1}", games as f64 / secs);
    println!("transitions_per_sec={:.1}", transitions as f64 / secs);
    println!("packed_state_bytes={}", packed_state_size());
    println!("work_state_bytes={}", work_state_size());
    println!(
        "player_counts 2={} 3={} 4={} 5={} 6={}",
        by_players[2], by_players[3], by_players[4], by_players[5], by_players[6]
    );
    if wins != games {
        std::process::exit(3);
    }
}
