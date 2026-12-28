use crate::command::Command;
use crate::engine::legal_commands;
use crate::error::TraceError;
use crate::rng::Rng;
use crate::session::Session;
use crate::state::Phase;

pub const DEFAULT_STEP_LIMIT: u32 = 8_000;

#[derive(Clone, Debug)]
pub struct PlayedGame {
    pub seed: u64,
    pub player_count: u8,
    pub session: Session,
}

pub fn player_count_for_seed(seed: u64) -> u8 {
    2 + (seed % 5) as u8
}

pub fn play_random_game(seed: u64) -> Result<PlayedGame, TraceError> {
    play_random_game_with(seed, player_count_for_seed(seed), DEFAULT_STEP_LIMIT)
}

pub fn play_random_game_with(
    seed: u64,
    player_count: u8,
    step_limit: u32,
) -> Result<PlayedGame, TraceError> {
    let mut session = Session::start(player_count, seed).map_err(session_err)?;
    let mut picker = Rng::new(seed ^ 0xA5A5_5A5A_C3C3_3C3C);
    for _ in 0..step_limit {
        if matches!(session.state().phase, Phase::GameOver { .. }) {
            return Ok(PlayedGame {
                seed,
                player_count,
                session,
            });
        }
        let legal = legal_commands(session.state());
        if legal.is_empty() {
            return Err(TraceError::Deadlock);
        }
        let choice = legal[picker.gen_range(legal.len())].clone();
        session.dispatch(choice).map_err(session_err)?;
    }
    if matches!(session.state().phase, Phase::GameOver { .. }) {
        Ok(PlayedGame {
            seed,
            player_count,
            session,
        })
    } else {
        Err(TraceError::StepLimit(step_limit))
    }
}

pub fn play_commands(commands: &[Command]) -> Result<Session, TraceError> {
    crate::session::replay_commands(commands).map_err(session_err)
}

fn session_err(err: crate::session::SessionError) -> TraceError {
    match err {
        crate::session::SessionError::Reject(e) => TraceError::Reject(e),
        crate::session::SessionError::Fold(e) => TraceError::Fold(e),
        crate::session::SessionError::Invariant(e) => TraceError::Invariant(e),
    }
}
