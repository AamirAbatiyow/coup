//! Multi-node room routing for Coup.
//!
//! Design notes, following p-stack:
//! - **Separate before serializing.** Each node owns its local room logs.
//!   Membership heartbeats are per-node records. The only shared mutable
//!   invariant is the per-room lease, updated with compare-and-swap.
//! - **Make operations idempotent.** Claim, apply, handoff, heartbeat, and
//!   reconcile read current state and converge after retries or crashes.

pub mod bus;
pub mod clock;
pub mod error;
pub mod hash;
pub mod node;
pub mod redis;
pub mod sim;
pub mod store;
pub mod types;

pub use bus::{BusMessage, ClusterBus, MemoryBus, MessageKind, Topic};
pub use clock::{Clock, ManualClock, SystemClock};
pub use error::{ClusterError, Result};
pub use hash::{fnv1a64, HashRing};
pub use node::{ClusterNode, NodeDeps};
pub use redis::{
    DisconnectedRedis, RecordingRedis, RedisBus, RedisConfig, RedisStores, RedisTransport,
};
pub use sim::ClusterSim;
pub use store::{LeaseStore, MembershipStore, MemoryStores, SnapshotStore};
pub use types::{
    ClusterConfig, Epoch, Fence, LeasePhase, MemberRecord, MessageId, NodeId, RoomId, RoomLease,
    RoomSnapshot, Route, SubmitResult,
};
