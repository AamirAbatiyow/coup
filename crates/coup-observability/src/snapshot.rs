use crate::config::{Config, SnapshotBackend};
use crate::rooms::RoomSnapshot;
use parking_lot::Mutex;
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SnapshotError {
    #[error("sqlite: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Message(String),
}

pub trait RoomSnapshotStore: Send + Sync {
    fn save(&self, snapshot: &RoomSnapshot) -> Result<(), SnapshotError>;
    fn load(&self, room_id: &str) -> Result<Option<RoomSnapshot>, SnapshotError>;
    fn list(&self) -> Result<Vec<RoomSnapshot>, SnapshotError>;
    fn delete(&self, room_id: &str) -> Result<bool, SnapshotError>;
    fn ping(&self) -> Result<(), SnapshotError>;
    fn flush(&self) -> Result<(), SnapshotError>;
}

#[derive(Default)]
pub struct MemoryRoomSnapshotStore {
    rooms: Mutex<HashMap<String, RoomSnapshot>>,
}

impl MemoryRoomSnapshotStore {
    pub fn new() -> Self {
        Self::default()
    }
}

impl RoomSnapshotStore for MemoryRoomSnapshotStore {
    fn save(&self, snapshot: &RoomSnapshot) -> Result<(), SnapshotError> {
        let mut rooms = self.rooms.lock();
        match rooms.get(&snapshot.room_id) {
            Some(existing) if existing.version > snapshot.version => Ok(()),
            Some(existing) if existing == snapshot => Ok(()),
            _ => {
                rooms.insert(snapshot.room_id.clone(), snapshot.clone());
                Ok(())
            }
        }
    }

    fn load(&self, room_id: &str) -> Result<Option<RoomSnapshot>, SnapshotError> {
        Ok(self.rooms.lock().get(room_id).cloned())
    }

    fn list(&self) -> Result<Vec<RoomSnapshot>, SnapshotError> {
        let mut rooms: Vec<_> = self.rooms.lock().values().cloned().collect();
        rooms.sort_by(|a, b| a.room_id.cmp(&b.room_id));
        Ok(rooms)
    }

    fn delete(&self, room_id: &str) -> Result<bool, SnapshotError> {
        Ok(self.rooms.lock().remove(room_id).is_some())
    }

    fn ping(&self) -> Result<(), SnapshotError> {
        Ok(())
    }

    fn flush(&self) -> Result<(), SnapshotError> {
        Ok(())
    }
}

pub struct SqliteRoomSnapshotStore {
    path: PathBuf,
    conn: Mutex<Connection>,
}

impl SqliteRoomSnapshotStore {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, SnapshotError> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let conn = Connection::open(&path)?;
        configure(&conn)?;
        migrate(&conn)?;
        Ok(Self {
            path,
            conn: Mutex::new(conn),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

fn configure(conn: &Connection) -> Result<(), SnapshotError> {
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "synchronous", "FULL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.pragma_update(None, "temp_store", "MEMORY")?;
    conn.pragma_update(None, "wal_autocheckpoint", 1000)?;
    Ok(())
}

fn migrate(conn: &Connection) -> Result<(), SnapshotError> {
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS room_snapshots (
            room_id TEXT PRIMARY KEY NOT NULL,
            version INTEGER NOT NULL,
            updated_at_ms INTEGER NOT NULL,
            payload TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS schema_meta (
            key TEXT PRIMARY KEY NOT NULL,
            value TEXT NOT NULL
        );
        INSERT OR IGNORE INTO schema_meta(key, value) VALUES ('version', '1');
        "#,
    )?;
    Ok(())
}

impl RoomSnapshotStore for SqliteRoomSnapshotStore {
    fn save(&self, snapshot: &RoomSnapshot) -> Result<(), SnapshotError> {
        let payload = serde_json::to_string(snapshot)?;
        let conn = self.conn.lock();
        conn.execute("BEGIN IMMEDIATE", [])?;
        let result = (|| {
            let current: Option<i64> = conn
                .query_row(
                    "SELECT version FROM room_snapshots WHERE room_id = ?1",
                    params![snapshot.room_id],
                    |row| row.get(0),
                )
                .optional()?;
            if let Some(version) = current {
                if version as u64 > snapshot.version {
                    return Ok(());
                }
            }
            conn.execute(
                r#"
                INSERT INTO room_snapshots(room_id, version, updated_at_ms, payload)
                VALUES (?1, ?2, ?3, ?4)
                ON CONFLICT(room_id) DO UPDATE SET
                    version = excluded.version,
                    updated_at_ms = excluded.updated_at_ms,
                    payload = excluded.payload
                WHERE excluded.version >= room_snapshots.version
                "#,
                params![
                    snapshot.room_id,
                    snapshot.version as i64,
                    snapshot.updated_at_ms as i64,
                    payload
                ],
            )?;
            Ok(())
        })();
        match result {
            Ok(()) => {
                conn.execute("COMMIT", [])?;
                Ok(())
            }
            Err(err) => {
                let _ = conn.execute("ROLLBACK", []);
                Err(err)
            }
        }
    }

    fn load(&self, room_id: &str) -> Result<Option<RoomSnapshot>, SnapshotError> {
        let conn = self.conn.lock();
        let payload: Option<String> = conn
            .query_row(
                "SELECT payload FROM room_snapshots WHERE room_id = ?1",
                params![room_id],
                |row| row.get(0),
            )
            .optional()?;
        match payload {
            Some(payload) => Ok(Some(serde_json::from_str(&payload)?)),
            None => Ok(None),
        }
    }

    fn list(&self) -> Result<Vec<RoomSnapshot>, SnapshotError> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare("SELECT payload FROM room_snapshots ORDER BY room_id ASC")?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(serde_json::from_str(&row?)?);
        }
        Ok(out)
    }

    fn delete(&self, room_id: &str) -> Result<bool, SnapshotError> {
        let conn = self.conn.lock();
        let n = conn.execute(
            "DELETE FROM room_snapshots WHERE room_id = ?1",
            params![room_id],
        )?;
        Ok(n > 0)
    }

    fn ping(&self) -> Result<(), SnapshotError> {
        let conn = self.conn.lock();
        conn.query_row("SELECT 1", [], |_| Ok(()))?;
        Ok(())
    }

    fn flush(&self) -> Result<(), SnapshotError> {
        let conn = self.conn.lock();
        conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")?;
        Ok(())
    }
}

pub fn open_store(config: &Config) -> Result<Arc<dyn RoomSnapshotStore>, SnapshotError> {
    match config.snapshot_backend {
        SnapshotBackend::Memory => Ok(Arc::new(MemoryRoomSnapshotStore::new())),
        SnapshotBackend::Sqlite => Ok(Arc::new(SqliteRoomSnapshotStore::open(
            &config.snapshot_path,
        )?)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rooms::{PlayerSnapshot, RoomPhase};

    fn sample(id: &str, version: u64) -> RoomSnapshot {
        RoomSnapshot {
            room_id: id.into(),
            version,
            created_at_ms: 1,
            updated_at_ms: version,
            phase: RoomPhase::Lobby,
            players: vec![PlayerSnapshot {
                player_id: "p1".into(),
                name: "Aamir".into(),
            }],
            game_state: serde_json::json!({"seed": 7}),
        }
    }

    fn exercise(store: &dyn RoomSnapshotStore) {
        let first = sample("ABCD", 1);
        store.save(&first).unwrap();
        store.save(&first).unwrap();
        assert_eq!(store.load("ABCD").unwrap().unwrap(), first);

        let newer = sample("ABCD", 2);
        store.save(&newer).unwrap();
        store.save(&first).unwrap();
        assert_eq!(store.load("ABCD").unwrap().unwrap().version, 2);

        assert_eq!(store.list().unwrap().len(), 1);
        assert!(store.delete("ABCD").unwrap());
        assert!(!store.delete("ABCD").unwrap());
        store.ping().unwrap();
        store.flush().unwrap();
    }

    #[test]
    fn memory_store_is_idempotent() {
        exercise(&MemoryRoomSnapshotStore::new());
    }

    #[test]
    fn sqlite_wal_store_survives_reopen() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("rooms.db");
        {
            let store = SqliteRoomSnapshotStore::open(&path).unwrap();
            exercise(&store);
            store.save(&sample("ROOM", 1)).unwrap();
            store.flush().unwrap();
        }
        let store = SqliteRoomSnapshotStore::open(&path).unwrap();
        let loaded = store.load("ROOM").unwrap().unwrap();
        assert_eq!(loaded.room_id, "ROOM");
        assert_eq!(loaded.players[0].name, "Aamir");
        let mode: String = {
            let conn = rusqlite::Connection::open(&path).unwrap();
            conn.query_row("PRAGMA journal_mode", [], |row| row.get(0))
                .unwrap()
        };
        assert_eq!(mode.to_lowercase(), "wal");
    }

    #[test]
    fn sqlite_open_is_idempotent() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("rooms.db");
        SqliteRoomSnapshotStore::open(&path).unwrap();
        SqliteRoomSnapshotStore::open(&path).unwrap();
    }
}
