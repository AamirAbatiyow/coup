//! Random legal-move rollouts for fuzzing and bot search.

use crate::engine::{apply_work, legal_moves_work};
use crate::invariants::check_work;
use crate::rng::random_index;
use crate::types::*;
use crate::work::Work;
use crate::PackedState;

/// Default transition cap. Random Coup games finish far below this.
pub const DEFAULT_STEP_CAP: u32 = 8_192;

/// Play one random legal-move game on the unpacked working state.
pub fn play_work(
    n_players: u8,
    seed: u64,
    step_cap: u32,
    mut on_transition: impl FnMut(&Work) -> Result<(), InvariantFailure>,
) -> Result<GameResult, InvariantFailure> {
    let mut work =
        Work::deal(n_players, seed, DEFAULT_BANK).map_err(|_| InvariantFailure::BadPlayers)?;
    check_work(&work)?;
    on_transition(&work)?;
    let mut transitions = 0u32;
    while work.phase != Phase::GameOver {
        if transitions >= step_cap {
            return Ok(GameResult {
                winner: None,
                transitions,
                finished: false,
            });
        }
        let moves = legal_moves_work(&work);
        if moves.is_empty() {
            return Err(InvariantFailure::Deadlock);
        }
        let idx = random_index(&mut work.rng, moves.len() as u8);
        let mv = moves.as_slice()[idx as usize];
        apply_work(&mut work, mv).map_err(|_| InvariantFailure::Deadlock)?;
        transitions += 1;
        check_work(&work)?;
        on_transition(&work)?;
    }
    Ok(GameResult {
        winner: Some(work.winner),
        transitions,
        finished: true,
    })
}

/// Play one random game through the packed public API.
pub fn play_packed(
    n_players: u8,
    seed: u64,
    step_cap: u32,
) -> Result<GameResult, InvariantFailure> {
    let mut state =
        PackedState::new_game(n_players, seed).map_err(|_| InvariantFailure::BadPlayers)?;
    state.check_invariants()?;
    let mut transitions = 0u32;
    while !state.is_over() {
        if transitions >= step_cap {
            return Ok(GameResult {
                winner: None,
                transitions,
                finished: false,
            });
        }
        let moves = state.legal_moves();
        if moves.is_empty() {
            return Err(InvariantFailure::Deadlock);
        }
        // Mix the packed RNG with the transition count so policy noise is not
        // identical to the engine shuffle stream after unpack.
        let mut policy = seed ^ ((transitions as u64) << 32) ^ 0xD1B5_4A32_D192_ED03;
        let idx = random_index(&mut policy, moves.len() as u8);
        let mv = moves.as_slice()[idx as usize];
        state = state.apply(mv).map_err(|_| InvariantFailure::Deadlock)?;
        transitions += 1;
        state.check_invariants()?;
    }
    Ok(GameResult {
        winner: state.winner(),
        transitions,
        finished: true,
    })
}

/// Fast rollout used by the throughput bench. No invariant checks.
pub fn play_fast(n_players: u8, seed: u64, step_cap: u32) -> GameResult {
    let mut work = match Work::deal(n_players, seed, DEFAULT_BANK) {
        Ok(work) => work,
        Err(_) => {
            return GameResult {
                winner: None,
                transitions: 0,
                finished: false,
            }
        }
    };
    let mut transitions = 0u32;
    while work.phase != Phase::GameOver && transitions < step_cap {
        let moves = legal_moves_work(&work);
        if moves.is_empty() {
            break;
        }
        let idx = random_index(&mut work.rng, moves.len() as u8);
        let mv = moves.as_slice()[idx as usize];
        if apply_work(&mut work, mv).is_err() {
            break;
        }
        transitions += 1;
    }
    GameResult {
        winner: if work.phase == Phase::GameOver {
            Some(work.winner)
        } else {
            None
        },
        transitions,
        finished: work.phase == Phase::GameOver,
    }
}
