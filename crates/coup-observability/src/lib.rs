//! Production observability and crash-safe room persistence for Coup.

pub mod app;
pub mod config;
pub mod health;
pub mod logging;
pub mod metrics;
pub mod rooms;
pub mod shutdown;
pub mod snapshot;

pub use app::{router, serve, AppState};
pub use config::Config;
pub use health::Health;
pub use logging::init_tracing;
pub use metrics::Metrics;
pub use rooms::{RoomPhase, RoomRegistry, RoomSnapshot, RoomView};
pub use shutdown::Drain;
pub use snapshot::{
    open_store, MemoryRoomSnapshotStore, RoomSnapshotStore, SnapshotError, SqliteRoomSnapshotStore,
};
