use serde::{Deserialize, Serialize};

use crate::error::FoldError;
use crate::event::{DomainEvent, EventRecord};
use crate::fold::{apply_event, fold};
use crate::state::GameState;

/// Append-only typed event log. History cannot be rewritten or truncated.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventLog {
    records: Vec<EventRecord>,
}

impl EventLog {
    pub fn new() -> Self {
        Self {
            records: Vec::new(),
        }
    }

    pub fn from_events(events: Vec<DomainEvent>) -> Result<Self, FoldError> {
        let mut log = Self::new();
        let mut state = GameState::unstarted();
        for event in events {
            state = apply_event(state, &event)?;
            log.append_applied(event, &state);
        }
        Ok(log)
    }

    pub fn from_json(raw: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(raw)
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    pub fn records(&self) -> &[EventRecord] {
        &self.records
    }

    pub fn events(&self) -> Vec<DomainEvent> {
        self.records.iter().map(|r| r.event.clone()).collect()
    }

    pub fn get(&self, seq: u64) -> Option<&EventRecord> {
        self.records.get(seq as usize)
    }

    /// Append one event after it has been applied to `state_after`.
    pub(crate) fn append_applied(&mut self, event: DomainEvent, state_after: &GameState) {
        let seq = self.records.len() as u64;
        self.records.push(EventRecord {
            seq,
            turn: state_after.turn,
            phase: state_after.phase.kind(),
            event,
        });
    }

    pub fn fold(&self) -> Result<GameState, FoldError> {
        fold(&self.events())
    }

    pub fn fold_through(&self, seq: u64) -> Result<GameState, FoldError> {
        if self.records.is_empty() {
            return Err(FoldError::Empty);
        }
        let end = (seq as usize).saturating_add(1).min(self.records.len());
        fold(&self.events()[..end])
    }
}
