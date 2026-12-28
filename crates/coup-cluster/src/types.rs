use serde::{Deserialize, Serialize};
use std::fmt;

macro_rules! string_id {
    ($name:ident) => {
        #[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        pub struct $name(pub String);

        impl $name {
            pub fn new(value: impl Into<String>) -> Self {
                Self(value.into())
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl From<&str> for $name {
            fn from(value: &str) -> Self {
                Self(value.to_string())
            }
        }

        impl From<String> for $name {
            fn from(value: String) -> Self {
                Self(value)
            }
        }
    };
}

string_id!(NodeId);
string_id!(RoomId);

/// Monotonic ownership token. A write is accepted only when it matches the lease.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Fence(pub u64);

/// Room incarnation. Increments when ownership is claimed after loss or handoff.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Epoch(pub u64);

/// Dedup key for bus messages. Unique per originating node.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MessageId {
    pub node: NodeId,
    pub seq: u64,
}

impl fmt::Display for MessageId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.node, self.seq)
    }
}

/// Opaque room bytes plus the fence that produced them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomSnapshot {
    pub room_id: RoomId,
    pub owner: NodeId,
    pub fence: Fence,
    pub epoch: Epoch,
    pub log: Vec<Vec<u8>>,
    pub applied: Vec<u64>,
}

impl RoomSnapshot {
    pub fn empty(room_id: RoomId, owner: NodeId, fence: Fence, epoch: Epoch) -> Self {
        Self {
            room_id,
            owner,
            fence,
            epoch,
            log: Vec::new(),
            applied: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LeasePhase {
    Active,
    Migrating {
        from: NodeId,
        to: NodeId,
        started_at_ms: u64,
    },
}

/// Shared ownership record. This is the one invariant that requires CAS.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomLease {
    pub room_id: RoomId,
    pub owner: NodeId,
    pub fence: Fence,
    pub epoch: Epoch,
    pub expires_at_ms: u64,
    pub phase: LeasePhase,
}

impl RoomLease {
    pub fn is_expired(&self, now_ms: u64) -> bool {
        now_ms >= self.expires_at_ms
    }

    pub fn is_active_owner(&self, node: &NodeId, now_ms: u64) -> bool {
        !self.is_expired(now_ms) && self.owner == *node && matches!(self.phase, LeasePhase::Active)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemberRecord {
    pub node_id: NodeId,
    pub last_heartbeat_ms: u64,
    pub generation: u64,
}

impl MemberRecord {
    pub fn is_live(&self, now_ms: u64, ttl_ms: u64) -> bool {
        now_ms.saturating_sub(self.last_heartbeat_ms) < ttl_ms
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Route {
    Local {
        fence: Fence,
        epoch: Epoch,
    },
    Remote {
        node: NodeId,
        fence: Fence,
        epoch: Epoch,
    },
    Migrating {
        from: NodeId,
        to: NodeId,
    },
    Unassigned {
        preferred: NodeId,
    },
    Fenced,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SubmitResult {
    Applied { fence: Fence, log_len: usize },
    Duplicate { fence: Fence, log_len: usize },
    Forwarded { to: NodeId },
}

#[derive(Clone, Debug)]
pub struct ClusterConfig {
    pub lease_ttl_ms: u64,
    pub heartbeat_ttl_ms: u64,
    pub migration_timeout_ms: u64,
    pub vnode_count: usize,
    pub voters: usize,
}

impl Default for ClusterConfig {
    fn default() -> Self {
        Self {
            lease_ttl_ms: 3_000,
            heartbeat_ttl_ms: 3_000,
            migration_timeout_ms: 5_000,
            vnode_count: 64,
            voters: 1,
        }
    }
}

impl ClusterConfig {
    pub fn majority(&self) -> usize {
        self.voters / 2 + 1
    }
}
