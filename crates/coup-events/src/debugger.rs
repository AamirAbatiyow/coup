use serde::{Deserialize, Serialize};

use crate::action::PhaseKind;
use crate::error::DebugError;
use crate::event::EventRecord;
use crate::fold::fold;
use crate::log::EventLog;
use crate::state::GameState;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inspection {
    pub seq: u64,
    pub turn: u32,
    pub phase: PhaseKind,
    pub event: EventRecord,
    pub state: GameState,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimelineEntry {
    pub seq: u64,
    pub turn: u32,
    pub phase: PhaseKind,
    pub event: String,
}

/// Time-travel over an append-only log by folding event 0..=N.
pub struct Debugger<'a> {
    log: &'a EventLog,
}

impl<'a> Debugger<'a> {
    pub fn new(log: &'a EventLog) -> Self {
        Self { log }
    }

    pub fn at_event(&self, seq: u64) -> Result<Inspection, DebugError> {
        let record = self
            .log
            .get(seq)
            .ok_or(DebugError::UnknownSeq(seq))?
            .clone();
        let state = self.log.fold_through(seq)?;
        Ok(Inspection {
            seq,
            turn: record.turn,
            phase: record.phase,
            event: record,
            state,
        })
    }

    pub fn at_turn(&self, turn: u32) -> Result<Inspection, DebugError> {
        let record = self
            .log
            .records()
            .iter()
            .find(|r| r.turn == turn)
            .ok_or(DebugError::UnknownTurn(turn))?;
        self.at_event(record.seq)
    }

    pub fn at_phase(&self, turn: u32, phase: PhaseKind) -> Result<Inspection, DebugError> {
        let record = self
            .log
            .records()
            .iter()
            .find(|r| r.turn == turn && r.phase == phase)
            .ok_or(DebugError::UnknownPhase {
                turn,
                phase: phase.to_string(),
            })?;
        self.at_event(record.seq)
    }

    pub fn latest(&self) -> Result<Inspection, DebugError> {
        let last = self
            .log
            .records()
            .last()
            .ok_or(DebugError::Fold(crate::error::FoldError::Empty))?;
        self.at_event(last.seq)
    }

    pub fn timeline(&self) -> Vec<TimelineEntry> {
        self.log
            .records()
            .iter()
            .map(|r| TimelineEntry {
                seq: r.seq,
                turn: r.turn,
                phase: r.phase,
                event: r.event.name().to_string(),
            })
            .collect()
    }

    pub fn reconstruct(&self) -> Result<GameState, DebugError> {
        Ok(fold(&self.log.events())?)
    }
}
