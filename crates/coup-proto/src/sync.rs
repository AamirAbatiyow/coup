use std::collections::VecDeque;

use crate::codec::{decode_frame, encode_payload};
use crate::delta::{apply_patches, diff_views};
use crate::error::ProtoError;
use crate::model::{Codec, DeltaBody, EventView, Payload, PlayerId, Seq, SnapshotBody, TableView};

/// Result of feeding one inbound frame to a client.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ingest {
    Applied { seq: Seq },
    Snapshot { seq: Seq },
    Duplicate { seq: Seq },
    Gap { expected: Seq, got: Seq },
}

/// Client-side reconstruction of one player's table view.
#[derive(Clone, Debug)]
pub struct ClientSync {
    pub last_seq: Seq,
    pub view: Option<TableView>,
    pub events: Vec<EventView>,
}

impl ClientSync {
    pub fn new() -> Self {
        Self {
            last_seq: Seq::ZERO,
            view: None,
            events: Vec::new(),
        }
    }

    pub fn ingest(&mut self, buf: &[u8]) -> Result<Ingest, ProtoError> {
        let (frame, payload) = decode_frame(buf)?;
        self.ingest_payload(frame.seq, payload)
    }

    pub fn ingest_payload(&mut self, seq: Seq, payload: Payload) -> Result<Ingest, ProtoError> {
        match payload {
            Payload::Snapshot(SnapshotBody { view, events }) => {
                self.view = Some(view);
                self.events.extend(events);
                self.last_seq = seq;
                Ok(Ingest::Snapshot { seq })
            }
            Payload::Delta(delta) => self.apply_delta(seq, delta),
            _ => Ok(Ingest::Applied { seq }),
        }
    }

    fn apply_delta(&mut self, seq: Seq, delta: DeltaBody) -> Result<Ingest, ProtoError> {
        if seq.0 <= self.last_seq.0 && self.last_seq != Seq::ZERO {
            return Ok(Ingest::Duplicate { seq });
        }
        let expected = if self.last_seq == Seq::ZERO {
            Seq(1)
        } else {
            self.last_seq.next()
        };
        if seq != expected {
            return Ok(Ingest::Gap { expected, got: seq });
        }
        if delta.base_seq != self.last_seq {
            return Err(ProtoError::BaseSeqMismatch {
                base: delta.base_seq.0,
                client: self.last_seq.0,
            });
        }
        let view = self.view.as_mut().ok_or(ProtoError::HistoryMiss(seq.0))?;
        apply_patches(view, &delta.patches)?;
        self.events.extend(delta.events);
        self.last_seq = seq;
        Ok(Ingest::Applied { seq })
    }
}

impl Default for ClientSync {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Debug)]
struct Sent {
    seq: Seq,
    frame: Vec<u8>,
}

/// Per-viewer outbound sequencer with a replay window for reconnect.
#[derive(Clone, Debug)]
pub struct Outbox {
    codec: Codec,
    viewer: PlayerId,
    seq: Seq,
    view: Option<TableView>,
    history: VecDeque<Sent>,
    history_cap: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Recover {
    CaughtUp,
    Replay(Vec<Vec<u8>>),
    NeedSnapshot,
}

impl Outbox {
    pub fn new(codec: Codec, viewer: PlayerId, history_cap: usize) -> Self {
        Self {
            codec,
            viewer,
            seq: Seq::ZERO,
            view: None,
            history: VecDeque::new(),
            history_cap: history_cap.max(1),
        }
    }

    pub fn seq(&self) -> Seq {
        self.seq
    }

    pub fn viewer(&self) -> PlayerId {
        self.viewer
    }

    /// First view is a snapshot. Later views become deltas against the last sent view.
    pub fn push(&mut self, view: TableView, events: Vec<EventView>) -> Result<Vec<u8>, ProtoError> {
        let next_seq = self.seq.next();
        let payload = match &self.view {
            None => Payload::Snapshot(SnapshotBody {
                view: view.clone(),
                events,
            }),
            Some(prev) => Payload::Delta(DeltaBody {
                base_seq: self.seq,
                patches: diff_views(prev, &view),
                events,
            }),
        };
        let frame = encode_payload(self.codec, next_seq, &payload)?;
        self.seq = next_seq;
        self.view = Some(view);
        self.history.push_back(Sent {
            seq: next_seq,
            frame: frame.clone(),
        });
        while self.history.len() > self.history_cap {
            self.history.pop_front();
        }
        Ok(frame)
    }

    /// After reconnect, replay missed frames when `last_seq` is still in the window.
    /// Seq 0 means the client has nothing and needs a snapshot.
    pub fn recover(&self, last_seq: Seq) -> Recover {
        if last_seq == self.seq {
            return Recover::CaughtUp;
        }
        if last_seq.0 > self.seq.0 {
            return Recover::NeedSnapshot;
        }
        if last_seq == Seq::ZERO {
            return Recover::NeedSnapshot;
        }
        let Some(oldest) = self.history.front() else {
            return Recover::NeedSnapshot;
        };
        // History stores frames after they are sent. The client at last_seq needs
        // every frame with seq > last_seq. Those frames must still be buffered,
        // which means oldest.seq <= last_seq + 1.
        if oldest.seq.0 > last_seq.0.saturating_add(1) {
            return Recover::NeedSnapshot;
        }
        let frames: Vec<Vec<u8>> = self
            .history
            .iter()
            .filter(|sent| sent.seq.0 > last_seq.0)
            .map(|sent| sent.frame.clone())
            .collect();
        if frames.is_empty() {
            Recover::NeedSnapshot
        } else {
            Recover::Replay(frames)
        }
    }

    pub fn snapshot_frame(&self, events: Vec<EventView>) -> Result<Vec<u8>, ProtoError> {
        let view = self
            .view
            .clone()
            .ok_or(ProtoError::HistoryMiss(self.seq.0))?;
        encode_payload(
            self.codec,
            self.seq,
            &Payload::Snapshot(SnapshotBody { view, events }),
        )
    }
}
