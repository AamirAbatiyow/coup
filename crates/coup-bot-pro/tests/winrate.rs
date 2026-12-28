use coup_bot_pro::{choose, Difficulty};
use coup_table::{play_game, random_command, Rng};

#[derive(Clone, Copy)]
enum Seat {
    Random,
    Bot(Difficulty),
}

struct Table {
    games: u32,
    wins: [u32; 2],
}

fn play_match(games: u32, seed0: u64, seats: [Seat; 2]) -> Table {
    let mut wins = [0u32; 2];
    for i in 0..games {
        let shark_seat = (i % 2) as u8;
        let seed = seed0 + i as u64 * 17;
        let (winner, _) = play_game(2, seed, |seat, obs, rng| {
            let assigned = if seat == shark_seat {
                seats[0]
            } else {
                seats[1]
            };
            match assigned {
                Seat::Random => random_command(obs, rng),
                Seat::Bot(diff) => choose(diff, obs, rng),
            }
        })
        .unwrap_or_else(|e| panic!("game {i} failed: {e}"));
        if winner == shark_seat {
            wins[0] += 1;
        } else {
            wins[1] += 1;
        }
    }
    Table { games, wins }
}

fn pct(wins: u32, games: u32) -> f64 {
    100.0 * wins as f64 / games as f64
}

fn print_row(name: &str, table: &Table) {
    println!(
        "{:<28} {:>6} {:>8} {:>8} {:>8.2}% {:>8.2}%",
        name,
        table.games,
        table.wins[0],
        table.wins[1],
        pct(table.wins[0], table.games),
        pct(table.wins[1], table.games)
    );
}

#[test]
fn win_rate_tables() {
    let release = !cfg!(debug_assertions);
    let shark_games = if release { 5000 } else { 200 };
    let side_games = if release { 1000 } else { 80 };

    println!();
    println!(
        "{:<28} {:>6} {:>8} {:>8} {:>9} {:>9}",
        "matchup", "games", "A wins", "B wins", "A win%", "B win%"
    );

    let rr = play_match(side_games, 100, [Seat::Random, Seat::Random]);
    print_row("Random vs Random", &rr);

    let casual = play_match(
        side_games,
        200,
        [Seat::Bot(Difficulty::Casual), Seat::Random],
    );
    print_row("Casual vs Random", &casual);

    let tactical = play_match(
        side_games,
        300,
        [Seat::Bot(Difficulty::Tactical), Seat::Random],
    );
    print_row("Tactical vs Random", &tactical);

    let shark = play_match(
        shark_games,
        400,
        [Seat::Bot(Difficulty::Shark), Seat::Random],
    );
    print_row("Shark vs Random", &shark);

    let shark_casual = play_match(
        side_games,
        500,
        [Seat::Bot(Difficulty::Shark), Seat::Bot(Difficulty::Casual)],
    );
    print_row("Shark vs Casual", &shark_casual);

    let shark_tactical = play_match(
        side_games,
        600,
        [
            Seat::Bot(Difficulty::Shark),
            Seat::Bot(Difficulty::Tactical),
        ],
    );
    print_row("Shark vs Tactical", &shark_tactical);

    let shark_rate = shark.wins[0] as f64 / shark.games as f64;
    let random_baseline = rr.wins[0] as f64 / rr.games as f64;
    assert!(
        shark.games == shark_games,
        "expected {shark_games} Shark games"
    );
    assert!(
        shark_rate >= 0.62,
        "Shark win rate {shark_rate:.4} is below the 62% floor"
    );
    assert!(
        shark_rate > random_baseline + 0.10,
        "Shark lift over Random baseline is too small: {shark_rate:.4} vs {random_baseline:.4}"
    );
    assert!(
        casual.wins[0] as f64 / casual.games as f64 > 0.50,
        "Casual should beat Random more often than not"
    );
    let casual_rate = casual.wins[0] as f64 / casual.games as f64;
    let tactical_rate = tactical.wins[0] as f64 / tactical.games as f64;
    assert!(
        tactical_rate + 0.02 >= casual_rate,
        "Tactical win rate {tactical_rate:.4} should not trail Casual {casual_rate:.4}"
    );
    let shark_vs_tactical = shark_tactical.wins[0] as f64 / shark_tactical.games as f64;
    if release {
        assert!(
            shark_vs_tactical >= 0.50,
            "Shark should not lose the head-to-head vs Tactical: {shark_vs_tactical:.4}"
        );
    }

    let _ = Rng::new(1);
}
