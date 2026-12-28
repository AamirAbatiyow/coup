use crate::metrics::Metrics;
use crate::snapshot::{RoomSnapshotStore, SnapshotError};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use thiserror::Error;
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoomPhase {
    Lobby,
    InGame,
    Completed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerSnapshot {
    pub player_id: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RoomSnapshot {
    pub room_id: String,
    pub version: u64,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
    pub phase: RoomPhase,
    pub players: Vec<PlayerSnapshot>,
    #[serde(default)]
    pub game_state: serde_json::Value,
}

#[derive(Clone, Debug, Serialize)]
pub struct RoomView {
    pub room_id: String,
    pub version: u64,
    pub phase: RoomPhase,
    pub players: Vec<PlayerSnapshot>,
    pub connected: usize,
}

#[derive(Debug, Error)]
pub enum RoomError {
    #[error("server is draining")]
    Draining,
    #[error("room not found")]
    NotFound,
    #[error("room is full")]
    Full,
    #[error("invalid room")]
    Invalid,
    #[error(transparent)]
    Snapshot(#[from] SnapshotError),
}

struct Room {
    snapshot: RoomSnapshot,
    connections: HashMap<String, u32>,
}

#[derive(Clone)]
pub struct RoomRegistry {
    inner: Arc<Inner>,
}

struct Inner {
    rooms: RwLock<HashMap<String, Room>>,
    store: Arc<dyn RoomSnapshotStore>,
    metrics: Metrics,
    draining: AtomicBool,
}

impl RoomRegistry {
    pub fn restore(
        store: Arc<dyn RoomSnapshotStore>,
        metrics: Metrics,
    ) -> Result<Self, SnapshotError> {
        let mut map = HashMap::new();
        for snapshot in store.list()? {
            map.insert(
                snapshot.room_id.clone(),
                Room {
                    snapshot,
                    connections: HashMap::new(),
                },
            );
        }
        let registry = Self {
            inner: Arc::new(Inner {
                rooms: RwLock::new(map),
                store,
                metrics,
                draining: AtomicBool::new(false),
            }),
        };
        registry.publish_gauges();
        Ok(registry)
    }

    pub fn set_draining(&self, draining: bool) {
        self.inner.draining.store(draining, Ordering::SeqCst);
    }

    pub fn is_draining(&self) -> bool {
        self.inner.draining.load(Ordering::SeqCst)
    }

    pub fn ping_store(&self) -> Result<(), SnapshotError> {
        self.inner.store.ping()
    }

    pub fn flush(&self) -> Result<(), SnapshotError> {
        self.inner.store.flush()
    }

    pub fn persist_all(&self) -> Result<(), SnapshotError> {
        let snapshots: Vec<_> = self
            .inner
            .rooms
            .read()
            .values()
            .map(|room| room.snapshot.clone())
            .collect();
        for snapshot in snapshots {
            self.inner.store.save(&snapshot)?;
        }
        Ok(())
    }

    pub fn list(&self) -> Vec<RoomView> {
        let mut views: Vec<_> = self.inner.rooms.read().values().map(Room::view).collect();
        views.sort_by(|a, b| a.room_id.cmp(&b.room_id));
        views
    }

    pub fn get(&self, room_id: &str) -> Option<RoomView> {
        self.inner.rooms.read().get(room_id).map(Room::view)
    }

    pub fn create(&self, room_id: Option<String>) -> Result<RoomView, RoomError> {
        self.ensure_accepting()?;
        let room_id = match room_id {
            Some(id) => normalize_room_id(&id)?,
            None => new_room_id(),
        };

        {
            let rooms = self.inner.rooms.read();
            if let Some(existing) = rooms.get(&room_id) {
                return Ok(existing.view());
            }
        }

        let now = now_ms();
        let snapshot = RoomSnapshot {
            room_id: room_id.clone(),
            version: 1,
            created_at_ms: now,
            updated_at_ms: now,
            phase: RoomPhase::Lobby,
            players: Vec::new(),
            game_state: serde_json::json!({}),
        };
        self.inner.store.save(&snapshot)?;

        let mut rooms = self.inner.rooms.write();
        if let Some(existing) = rooms.get(&room_id) {
            return Ok(existing.view());
        }
        let view = Room {
            snapshot: snapshot.clone(),
            connections: HashMap::new(),
        }
        .view();
        rooms.insert(
            room_id,
            Room {
                snapshot,
                connections: HashMap::new(),
            },
        );
        drop(rooms);
        self.publish_gauges();
        Ok(view)
    }

    pub fn join(&self, room_id: &str, player_id: &str, name: &str) -> Result<RoomView, RoomError> {
        self.ensure_accepting()?;
        let room_id = normalize_room_id(room_id)?;
        if player_id.trim().is_empty() || name.trim().is_empty() {
            return Err(RoomError::Invalid);
        }

        let mut rooms = self.inner.rooms.write();
        let room = rooms.get_mut(&room_id).ok_or(RoomError::NotFound)?;
        if room.snapshot.phase == RoomPhase::Completed {
            return Err(RoomError::Invalid);
        }
        if !room
            .snapshot
            .players
            .iter()
            .any(|player| player.player_id == player_id)
        {
            if room.snapshot.players.len() >= 6 {
                return Err(RoomError::Full);
            }
            room.snapshot.players.push(PlayerSnapshot {
                player_id: player_id.to_string(),
                name: name.trim().to_string(),
            });
            bump(&mut room.snapshot);
            self.inner.store.save(&room.snapshot)?;
        }
        *room.connections.entry(player_id.to_string()).or_insert(0) += 1;
        let view = room.view();
        drop(rooms);
        self.publish_gauges();
        Ok(view)
    }

    pub fn disconnect(&self, room_id: &str, player_id: &str) {
        let mut rooms = self.inner.rooms.write();
        if let Some(room) = rooms.get_mut(room_id) {
            if let Some(count) = room.connections.get_mut(player_id) {
                *count = count.saturating_sub(1);
                if *count == 0 {
                    room.connections.remove(player_id);
                }
            }
        }
        drop(rooms);
        self.publish_gauges();
    }

    pub fn start(&self, room_id: &str) -> Result<RoomView, RoomError> {
        self.ensure_accepting()?;
        self.mutate(room_id, |room| {
            if room.snapshot.phase == RoomPhase::Lobby && room.snapshot.players.len() >= 2 {
                room.snapshot.phase = RoomPhase::InGame;
                bump(&mut room.snapshot);
                true
            } else {
                false
            }
        })
    }

    pub fn complete(&self, room_id: &str) -> Result<RoomView, RoomError> {
        self.ensure_accepting()?;
        let mut rooms = self.inner.rooms.write();
        let room = rooms
            .get_mut(&normalize_room_id(room_id)?)
            .ok_or(RoomError::NotFound)?;
        if room.snapshot.phase != RoomPhase::Completed {
            room.snapshot.phase = RoomPhase::Completed;
            bump(&mut room.snapshot);
            self.inner.store.save(&room.snapshot)?;
            self.inner.metrics.inc_games_completed();
        }
        Ok(room.view())
    }

    pub fn active_rooms(&self) -> i64 {
        self.inner.rooms.read().len() as i64
    }

    pub fn connected_players(&self) -> i64 {
        self.inner
            .rooms
            .read()
            .values()
            .map(|room| room.connections.len() as i64)
            .sum()
    }

    fn mutate(
        &self,
        room_id: &str,
        f: impl FnOnce(&mut Room) -> bool,
    ) -> Result<RoomView, RoomError> {
        let room_id = normalize_room_id(room_id)?;
        let mut rooms = self.inner.rooms.write();
        let room = rooms.get_mut(&room_id).ok_or(RoomError::NotFound)?;
        if f(room) {
            self.inner.store.save(&room.snapshot)?;
        }
        Ok(room.view())
    }

    fn ensure_accepting(&self) -> Result<(), RoomError> {
        if self.is_draining() {
            Err(RoomError::Draining)
        } else {
            Ok(())
        }
    }

    fn publish_gauges(&self) {
        self.inner.metrics.set_active_rooms(self.active_rooms());
        self.inner
            .metrics
            .set_connected_players(self.connected_players());
    }
}

impl Room {
    fn view(&self) -> RoomView {
        RoomView {
            room_id: self.snapshot.room_id.clone(),
            version: self.snapshot.version,
            phase: self.snapshot.phase.clone(),
            players: self.snapshot.players.clone(),
            connected: self.connections.len(),
        }
    }
}

fn bump(snapshot: &mut RoomSnapshot) {
    snapshot.version += 1;
    snapshot.updated_at_ms = now_ms();
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn new_room_id() -> String {
    Uuid::new_v4().simple().to_string()[..6].to_ascii_uppercase()
}

fn normalize_room_id(room_id: &str) -> Result<String, RoomError> {
    let id = room_id.trim().to_ascii_uppercase();
    if id.len() < 4 || id.len() > 12 || !id.chars().all(|c| c.is_ascii_alphanumeric()) {
        Err(RoomError::Invalid)
    } else {
        Ok(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapshot::MemoryRoomSnapshotStore;

    fn registry() -> RoomRegistry {
        RoomRegistry::restore(
            Arc::new(MemoryRoomSnapshotStore::new()),
            Metrics::new().unwrap(),
        )
        .unwrap()
    }

    #[test]
    fn create_with_id_is_idempotent() {
        let rooms = registry();
        let a = rooms.create(Some("table1".into())).unwrap();
        let b = rooms.create(Some("TABLE1".into())).unwrap();
        assert_eq!(a.room_id, "TABLE1");
        assert_eq!(a.version, b.version);
        assert_eq!(rooms.active_rooms(), 1);
    }

    #[test]
    fn complete_is_idempotent() {
        let rooms = registry();
        rooms.create(Some("GAME01".into())).unwrap();
        rooms.join("GAME01", "p1", "A").unwrap();
        rooms.join("GAME01", "p2", "B").unwrap();
        rooms.start("GAME01").unwrap();
        let first = rooms.complete("GAME01").unwrap();
        let second = rooms.complete("GAME01").unwrap();
        assert_eq!(first.phase, RoomPhase::Completed);
        assert_eq!(first.version, second.version);
    }
}
