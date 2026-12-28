use crate::command::Command;
use crate::engine::decide;
use crate::error::{FoldError, Reject};
use crate::fold::apply_event;
use crate::invariants::check_invariants;
use crate::log::EventLog;
use crate::rng::Rng;
use crate::state::GameState;

/// Live game whose state is produced only by folding appended events.
#[derive(Clone, Debug)]
pub struct Session {
    log: EventLog,
    state: GameState,
    rng: Rng,
    commands: Vec<Command>,
}

impl Session {
    pub fn start(player_count: u8, seed: u64) -> Result<Self, SessionError> {
        let mut session = Self {
            log: EventLog::new(),
            state: GameState::unstarted(),
            rng: Rng::new(seed),
            commands: Vec::new(),
        };
        session.dispatch(Command::Start { player_count, seed })?;
        Ok(session)
    }

    pub fn dispatch(&mut self, command: Command) -> Result<(), SessionError> {
        let events = decide(&self.state, &command, &mut self.rng)?;
        for event in &events {
            self.state = apply_event(self.state.clone(), event).map_err(SessionError::Fold)?;
            self.log.append_applied(event.clone(), &self.state);
        }
        check_invariants(&self.state).map_err(SessionError::Invariant)?;
        self.commands.push(command);
        Ok(())
    }

    pub fn play(&mut self, commands: &[Command]) -> Result<(), SessionError> {
        for command in commands {
            self.dispatch(command.clone())?;
        }
        Ok(())
    }

    pub fn state(&self) -> &GameState {
        &self.state
    }

    pub fn log(&self) -> &EventLog {
        &self.log
    }

    pub fn commands(&self) -> &[Command] {
        &self.commands
    }

    pub fn seed(&self) -> u64 {
        self.state.seed
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    #[error(transparent)]
    Reject(#[from] Reject),
    #[error(transparent)]
    Fold(#[from] FoldError),
    #[error(transparent)]
    Invariant(#[from] crate::error::InvariantError),
}

/// Replay a command list from seed 0 state. Used by the repro exporter.
pub fn replay_commands(commands: &[Command]) -> Result<Session, SessionError> {
    let mut session = Session {
        log: EventLog::new(),
        state: GameState::unstarted(),
        rng: Rng::new(0),
        commands: Vec::new(),
    };
    session.play(commands)?;
    Ok(session)
}
