use coup_engine::{
    apply, check_invariants, legal_commands, new_game, project_for_player, winner, GameState,
    Phase, PhaseView, PlayerId,
};
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};

const MAX_STEPS: u32 = 8_000;

#[cfg(debug_assertions)]
#[test]
fn smoke_fuzzer_debug() {
    let stats = run_fuzzer(2_000, 1);
    assert_eq!(stats.errors, 0);
    assert_eq!(stats.finished, stats.games);
    eprintln!(
        "smoke fuzz games={} finished={} transitions={} leaks={} deadlocks={}",
        stats.games, stats.finished, stats.transitions, stats.leaks, stats.deadlocks
    );
}

#[cfg(not(debug_assertions))]
#[test]
fn million_game_fuzzer() {
    let stats = run_fuzzer(1_000_000, 1);
    eprintln!(
        "fuzz games={} finished={} transitions={} leaks={} deadlocks={} errors={} by_players={:?}",
        stats.games,
        stats.finished,
        stats.transitions,
        stats.leaks,
        stats.deadlocks,
        stats.errors,
        stats.by_players
    );
    assert_eq!(stats.errors, 0);
    assert_eq!(stats.leaks, 0);
    assert_eq!(stats.deadlocks, 0);
    assert_eq!(stats.finished, 1_000_000);
    assert_eq!(stats.games, 1_000_000);
}

struct FuzzStats {
    games: u32,
    finished: u32,
    transitions: u64,
    leaks: u64,
    deadlocks: u64,
    errors: u64,
    by_players: [u32; 7],
}

fn run_fuzzer(games: u32, seed0: u64) -> FuzzStats {
    let mut stats = FuzzStats {
        games,
        finished: 0,
        transitions: 0,
        leaks: 0,
        deadlocks: 0,
        errors: 0,
        by_players: [0; 7],
    };
    for game in 0..games {
        let players = 2 + (game % 5) as u8;
        stats.by_players[players as usize] += 1;
        let mut rng = SmallRng::seed_from_u64(seed0.wrapping_add(game as u64 * 0x9E37_79B9));
        let mut state = match new_game(players, &mut rng) {
            Ok(state) => state,
            Err(_) => {
                stats.errors += 1;
                continue;
            }
        };
        if check_invariants(&state).is_err() || views_leak(&state) {
            stats.errors += 1;
            stats.leaks += 1;
            continue;
        }
        let mut steps = 0u32;
        let mut failed = false;
        while winner(&state).is_none() {
            let Some((actor, command)) = pick_move(&state, &mut rng) else {
                stats.deadlocks += 1;
                failed = true;
                break;
            };
            match apply(&state, actor, command, &mut rng) {
                Ok(next) => state = next,
                Err(_) => {
                    stats.errors += 1;
                    failed = true;
                    break;
                }
            }
            stats.transitions += 1;
            steps += 1;
            if check_invariants(&state).is_err() {
                stats.errors += 1;
                failed = true;
                break;
            }
            if views_leak(&state) {
                stats.leaks += 1;
                failed = true;
                break;
            }
            if steps >= MAX_STEPS {
                stats.deadlocks += 1;
                failed = true;
                break;
            }
        }
        if !failed && winner(&state).is_some() {
            stats.finished += 1;
        } else if !failed {
            stats.errors += 1;
        }
        if game > 0 && game % 100_000 == 0 {
            eprintln!(
                "fuzz progress games={} transitions={} leaks={} deadlocks={} errors={}",
                game, stats.transitions, stats.leaks, stats.deadlocks, stats.errors
            );
        }
    }
    stats
}

fn pick_move(state: &GameState, rng: &mut SmallRng) -> Option<(PlayerId, coup_engine::Command)> {
    let mut actors = [PlayerId::from_index(0); 6];
    let mut count = 0usize;
    for i in 0..state.player_count {
        let id = PlayerId::from_index(i);
        if !legal_commands(state, id).is_empty() {
            actors[count] = id;
            count += 1;
        }
    }
    if count == 0 {
        return None;
    }
    let actor = actors[rng.gen_range(0..count)];
    let moves = legal_commands(state, actor);
    let command = moves.as_slice()[rng.gen_range(0..moves.len as usize)];
    Some((actor, command))
}

fn views_leak(state: &GameState) -> bool {
    for i in 0..state.player_count {
        let viewer = PlayerId::from_index(i);
        let Ok(view) = project_for_player(state, viewer) else {
            return true;
        };
        let Ok(json) = serde_json::to_string(&view) else {
            return true;
        };
        if json.contains("\"id\"") || json.contains("\"deck\"") {
            return true;
        }
        if view.own_hidden[0] != state.players[i as usize].hidden_role(0)
            || view.own_hidden[1] != state.players[i as usize].hidden_role(1)
        {
            return true;
        }
        if view.deck_len != state.deck_len {
            return true;
        }
        for j in 0..state.player_count as usize {
            if j == i as usize {
                continue;
            }
            if view.players[j].hidden_count != state.players[j].hidden_count() {
                return true;
            }
            for slot in 0..2 {
                if let Some(card) = state.players[j].cards[slot] {
                    if !card.revealed && view.players[j].revealed[slot].is_some() {
                        return true;
                    }
                    if card.revealed && view.players[j].revealed[slot] != Some(card.role) {
                        return true;
                    }
                }
            }
        }
        if let Phase::AwaitExchange { .. } = state.phase {
            if viewer != state.current {
                match view.phase {
                    PhaseView::AwaitExchange {
                        drawn: seen,
                        hidden,
                        ..
                    } => {
                        if seen.is_some() || hidden.is_some() {
                            return true;
                        }
                    }
                    _ => return true,
                }
            }
        }
    }
    false
}
