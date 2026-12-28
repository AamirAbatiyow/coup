use crate::apply::apply;
use crate::config::RoomConfig;
use crate::ids::PlayerId;
use crate::invariants::{assert_invariants, check_invariants, InvariantFailure};
use crate::legal::legal_moves;
use crate::phase::Phase;
use crate::rng::Rng;
use crate::setup::create_game;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SimulationReport {
    pub games: u32,
    pub finished: u32,
    pub commands: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SimulationFailure {
    pub seed: u64,
    pub step: u32,
    pub message: String,
}

pub fn simulate_game(
    config: RoomConfig,
    player_count: usize,
    seed: u64,
    step_limit: u32,
) -> Result<u32, SimulationFailure> {
    let mut rng = Rng::seed(seed);
    let start = PlayerId::from_index((seed as usize) % player_count).ok_or(SimulationFailure {
        seed,
        step: 0,
        message: "invalid start seat".into(),
    })?;
    let mut state =
        create_game(config, player_count, start, &mut rng).map_err(|err| SimulationFailure {
            seed,
            step: 0,
            message: format!("setup failed: {err:?}"),
        })?;
    assert_invariants(&state);

    for step in 1..=step_limit {
        if matches!(state.phase, Phase::GameOver { .. }) {
            check_invariants(&state).map_err(|failure| SimulationFailure {
                seed,
                step,
                message: format!("{failure:?}"),
            })?;
            return Ok(step - 1);
        }
        let moves = legal_moves(&state);
        if moves.is_empty() {
            return Err(SimulationFailure {
                seed,
                step,
                message: format!("deadlock in {:?}", state.phase),
            });
        }
        let choice = rng.gen_range(moves.len());
        let mv = moves.get(choice).ok_or(SimulationFailure {
            seed,
            step,
            message: "missing legal move".into(),
        })?;
        state = apply(&state, mv.player, mv.command.clone(), &mut rng).map_err(|err| {
            SimulationFailure {
                seed,
                step,
                message: format!("legal move rejected: {err:?} {:?}", mv.command),
            }
        })?;
        if let Err(failure) = check_invariants(&state) {
            return Err(SimulationFailure {
                seed,
                step,
                message: format_failure(failure),
            });
        }
    }
    Err(SimulationFailure {
        seed,
        step: step_limit,
        message: "step limit reached without a winner".into(),
    })
}

pub fn simulate_many(
    configs: &[(RoomConfig, usize)],
    games: u32,
    seed0: u64,
) -> Result<SimulationReport, SimulationFailure> {
    let mut commands = 0u64;
    let mut finished = 0u32;
    for i in 0..games {
        let slot = configs
            .get((i as usize) % configs.len())
            .ok_or(SimulationFailure {
                seed: seed0 + u64::from(i),
                step: 0,
                message: "no configs".into(),
            })?;
        let steps = simulate_game(slot.0.clone(), slot.1, seed0 + u64::from(i), 8_000)?;
        commands += u64::from(steps);
        finished += 1;
    }
    Ok(SimulationReport {
        games,
        finished,
        commands,
    })
}

fn format_failure(failure: InvariantFailure) -> String {
    format!("{failure:?}")
}
