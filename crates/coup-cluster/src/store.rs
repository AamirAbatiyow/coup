use crate::error::{ClusterError, Result};
use crate::types::{MemberRecord, NodeId, RoomId, RoomLease, RoomSnapshot};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Each node writes only its own heartbeat record. Readers merge at query time.
pub trait MembershipStore: Send + Sync {
    fn heartbeat(&self, node: &NodeId, now_ms: u64, generation: u64) -> Result<()>;
    fn leave(&self, node: &NodeId) -> Result<()>;
    fn get_member(&self, node: &NodeId) -> Result<Option<MemberRecord>>;
    fn members(&self) -> Result<Vec<MemberRecord>>;
}

/// Per-room ownership. One writer is a real invariant, so updates use CAS.
pub trait LeaseStore: Send + Sync {
    fn get_lease(&self, room: &RoomId) -> Result<Option<RoomLease>>;
    fn cas(&self, room: &RoomId, expected: Option<&RoomLease>, next: RoomLease) -> Result<bool>;
    fn list(&self) -> Result<Vec<RoomLease>>;
}

/// Latest durable snapshot for a room. The current owner is the only writer.
pub trait SnapshotStore: Send + Sync {
    fn put(&self, snapshot: RoomSnapshot) -> Result<()>;
    fn get_snapshot(&self, room: &RoomId) -> Result<Option<RoomSnapshot>>;
}

#[derive(Default)]
struct MemoryState {
    members: HashMap<NodeId, MemberRecord>,
    leases: HashMap<RoomId, RoomLease>,
    snapshots: HashMap<RoomId, RoomSnapshot>,
}

/// In-process stores shared by a simulated cluster.
#[derive(Clone, Default)]
pub struct MemoryStores {
    inner: Arc<Mutex<MemoryState>>,
}

impl MemoryStores {
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, MemoryState>> {
        self.inner.lock().map_err(|_| ClusterError::Transport {
            reason: "memory store lock poisoned".into(),
        })
    }
}

impl MembershipStore for MemoryStores {
    fn heartbeat(&self, node: &NodeId, now_ms: u64, generation: u64) -> Result<()> {
        let mut state = self.lock()?;
        match state.members.get(node) {
            Some(existing) if existing.generation > generation => {
                // A newer incarnation already registered. Ignore the stale writer.
                Ok(())
            }
            _ => {
                state.members.insert(
                    node.clone(),
                    MemberRecord {
                        node_id: node.clone(),
                        last_heartbeat_ms: now_ms,
                        generation,
                    },
                );
                Ok(())
            }
        }
    }

    fn leave(&self, node: &NodeId) -> Result<()> {
        self.lock()?.members.remove(node);
        Ok(())
    }

    fn get_member(&self, node: &NodeId) -> Result<Option<MemberRecord>> {
        Ok(self.lock()?.members.get(node).cloned())
    }

    fn members(&self) -> Result<Vec<MemberRecord>> {
        let mut members: Vec<_> = self.lock()?.members.values().cloned().collect();
        members.sort_by(|a, b| a.node_id.cmp(&b.node_id));
        Ok(members)
    }
}

impl LeaseStore for MemoryStores {
    fn get_lease(&self, room: &RoomId) -> Result<Option<RoomLease>> {
        Ok(self.lock()?.leases.get(room).cloned())
    }

    fn cas(&self, room: &RoomId, expected: Option<&RoomLease>, next: RoomLease) -> Result<bool> {
        let mut state = self.lock()?;
        let current = state.leases.get(room);
        let matches = match (current, expected) {
            (None, None) => true,
            (Some(current), Some(expected)) => current == expected,
            _ => false,
        };
        if !matches {
            return Ok(false);
        }
        state.leases.insert(room.clone(), next);
        Ok(true)
    }

    fn list(&self) -> Result<Vec<RoomLease>> {
        let mut leases: Vec<_> = self.lock()?.leases.values().cloned().collect();
        leases.sort_by(|a, b| a.room_id.cmp(&b.room_id));
        Ok(leases)
    }
}

impl SnapshotStore for MemoryStores {
    fn put(&self, snapshot: RoomSnapshot) -> Result<()> {
        self.lock()?
            .snapshots
            .insert(snapshot.room_id.clone(), snapshot);
        Ok(())
    }

    fn get_snapshot(&self, room: &RoomId) -> Result<Option<RoomSnapshot>> {
        Ok(self.lock()?.snapshots.get(room).cloned())
    }
}

/// View that fails closed when the owning node is isolated from the fabric.
#[derive(Clone)]
pub struct PartitionGuard<T> {
    inner: T,
    isolated: Arc<dyn Fn() -> bool + Send + Sync>,
    node: NodeId,
}

impl<T> PartitionGuard<T> {
    pub fn new(inner: T, node: NodeId, isolated: Arc<dyn Fn() -> bool + Send + Sync>) -> Self {
        Self {
            inner,
            isolated,
            node,
        }
    }

    fn check(&self) -> Result<()> {
        if (self.isolated)() {
            Err(ClusterError::Partitioned {
                node: self.node.clone(),
            })
        } else {
            Ok(())
        }
    }
}

impl<T: MembershipStore> MembershipStore for PartitionGuard<T> {
    fn heartbeat(&self, node: &NodeId, now_ms: u64, generation: u64) -> Result<()> {
        self.check()?;
        self.inner.heartbeat(node, now_ms, generation)
    }

    fn leave(&self, node: &NodeId) -> Result<()> {
        self.check()?;
        self.inner.leave(node)
    }

    fn get_member(&self, node: &NodeId) -> Result<Option<MemberRecord>> {
        self.check()?;
        self.inner.get_member(node)
    }

    fn members(&self) -> Result<Vec<MemberRecord>> {
        self.check()?;
        self.inner.members()
    }
}

impl<T: LeaseStore> LeaseStore for PartitionGuard<T> {
    fn get_lease(&self, room: &RoomId) -> Result<Option<RoomLease>> {
        self.check()?;
        self.inner.get_lease(room)
    }

    fn cas(&self, room: &RoomId, expected: Option<&RoomLease>, next: RoomLease) -> Result<bool> {
        self.check()?;
        self.inner.cas(room, expected, next)
    }

    fn list(&self) -> Result<Vec<RoomLease>> {
        self.check()?;
        self.inner.list()
    }
}

impl<T: SnapshotStore> SnapshotStore for PartitionGuard<T> {
    fn put(&self, snapshot: RoomSnapshot) -> Result<()> {
        self.check()?;
        self.inner.put(snapshot)
    }

    fn get_snapshot(&self, room: &RoomId) -> Result<Option<RoomSnapshot>> {
        self.check()?;
        self.inner.get_snapshot(room)
    }
}
