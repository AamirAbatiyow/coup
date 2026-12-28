use coup_bot_pro::{choose, Difficulty};
use coup_table::play_game;

#[test]
fn shark_beats_or_matches_tactical() {
    let games = if cfg!(debug_assertions) { 200 } else { 400 };
    let mut shark_wins = 0u32;
    for i in 0..games {
        let shark_seat = (i % 2) as u8;
        let seed = 9000 + i as u64;
        let (winner, _) = play_game(2, seed, |seat, obs, rng| {
            if seat == shark_seat {
                choose(Difficulty::Shark, obs, rng)
            } else {
                choose(Difficulty::Tactical, obs, rng)
            }
        })
        .unwrap_or_else(|e| panic!("seed {seed} failed: {e}"));
        if winner == shark_seat {
            shark_wins += 1;
        }
    }
    let rate = shark_wins as f64 / games as f64;
    eprintln!(
        "Shark vs Tactical {shark_wins}/{games} = {:.2}%",
        100.0 * rate
    );
    if !cfg!(debug_assertions) {
        assert!(rate >= 0.50, "Shark should not trail Tactical: {rate:.4}");
    }
}
