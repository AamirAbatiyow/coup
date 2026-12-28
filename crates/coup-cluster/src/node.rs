use crate::bus::{BusInbox, BusMessage, ClusterBus, MessageKind, Topic};
use crate::clock::Clock;
use crate::error::{ClusterError, Result};
use crate::hash::HashRing;
use crate::store::{LeaseStore, MembershipStore, SnapshotStore};
use crate::types::{
    ClusterConfig, Epoch, Fence, LeasePhase, MemberRecord, MessageId, NodeId, RoomId, RoomLease,
    RoomSnapshot, Route, SubmitResult,
};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug)]
struct LocalRoom {
    fence: Fence,
    epoch: Epoch,
    frozen: bool,
    log: Vec<Vec<u8>>,
    applied: HashSet<u64>,
}

impl LocalRoom {
    fn from_snapshot(snapshot: &RoomSnapshot) -> Self {
        Self {
            fence: snapshot.fence,
            epoch: snapshot.epoch,
            frozen: false,
            log: snapshot.log.clone(),
            applied: snapshot.applied.iter().copied().collect(),
        }
    }

    fn snapshot(&self, room_id: RoomId, owner: NodeId) -> RoomSnapshot {
        let mut applied: Vec<u64> = self.applied.iter().copied().collect();
        applied.sort_unstable();
        RoomSnapshot {
            room_id,
            owner,
            fence: self.fence,
            epoch: self.epoch,
            log: self.log.clone(),
            applied,
        }
    }
}

struct NodeInner {
    ring: HashRing,
    live: Vec<NodeId>,
    local_rooms: HashMap<RoomId, LocalRoom>,
    next_seq: u64,
    fenced: bool,
    remote_results: HashMap<(RoomId, u64), SubmitResult>,
    remote_errors: HashMap<(RoomId, u64), ClusterError>,
}

/// Shared fabric handles injected into a node.
pub struct NodeDeps {
    pub clock: Arc<dyn Clock>,
    pub bus: Arc<dyn ClusterBus>,
    pub membership: Arc<dyn MembershipStore>,
    pub leases: Arc<dyn LeaseStore>,
    pub snapshots: Arc<dyn SnapshotStore>,
}

/// One cluster member. Room logs stay local; leases and membership live in stores.
pub struct ClusterNode {
    id: NodeId,
    generation: u64,
    config: ClusterConfig,
    clock: Arc<dyn Clock>,
    bus: Arc<dyn ClusterBus>,
    membership: Arc<dyn MembershipStore>,
    leases: Arc<dyn LeaseStore>,
    snapshots: Arc<dyn SnapshotStore>,
    inbox: BusInbox,
    inner: Mutex<NodeInner>,
}

impl ClusterNode {
    pub fn new(id: NodeId, generation: u64, config: ClusterConfig, deps: NodeDeps) -> Result<Self> {
        let inbox = deps.bus.subscribe(&id, Topic::Node(id.clone()))?;
        Ok(Self {
            id,
            generation,
            config,
            clock: deps.clock,
            bus: deps.bus,
            membership: deps.membership,
            leases: deps.leases,
            snapshots: deps.snapshots,
            inbox,
            inner: Mutex::new(NodeInner {
                ring: HashRing::default(),
                live: Vec::new(),
                local_rooms: HashMap::new(),
                next_seq: 1,
                fenced: false,
                remote_results: HashMap::new(),
                remote_errors: HashMap::new(),
            }),
        })
    }

    pub fn id(&self) -> &NodeId {
        &self.id
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn is_fenced(&self) -> bool {
        self.lock_inner().map(|inner| inner.fenced).unwrap_or(true)
    }

    pub fn local_rooms(&self) -> Vec<RoomId> {
        self.lock_inner()
            .map(|inner| {
                let mut rooms: Vec<_> = inner.local_rooms.keys().cloned().collect();
                rooms.sort();
                rooms
            })
            .unwrap_or_default()
    }

    pub fn room_log(&self, room: &RoomId) -> Option<Vec<Vec<u8>>> {
        self.lock_inner()
            .ok()
            .and_then(|inner| inner.local_rooms.get(room).map(|local| local.log.clone()))
    }

    pub fn room_fence(&self, room: &RoomId) -> Option<Fence> {
        self.lock_inner()
            .ok()
            .and_then(|inner| inner.local_rooms.get(room).map(|local| local.fence))
    }

    pub fn set_voters(&mut self, voters: usize) {
        self.config.voters = voters.max(1);
    }

    pub fn start(&self) -> Result<()> {
        self.poll()
    }

    pub fn leave(&self) -> Result<()> {
        let _ = self.membership.leave(&self.id);
        let mut inner = self.lock_inner()?;
        inner.fenced = true;
        for room in inner.local_rooms.values_mut() {
            room.frozen = true;
        }
        Ok(())
    }

    /// Drive heartbeats, inbox handling, lease renewals, and crash reconciliation.
    pub fn poll(&self) -> Result<()> {
        if let Err(err) = self.refresh_membership() {
            if matches!(err, ClusterError::Partitioned { .. }) {
                self.fence_self()?;
                return Ok(());
            }
            return Err(err);
        }
        if self.is_fenced() {
            // Drain stale inbox messages so a healed node does not apply them later
            // under an old fence. Handlers still reject writes while fenced.
            let _ = self.drain_inbox();
            return Ok(());
        }
        self.drain_inbox()?;
        self.renew_owned_leases()?;
        self.reconcile_local_rooms()?;
        self.reconcile_migrations()?;
        Ok(())
    }

    pub fn resolve(&self, room: &RoomId) -> Result<Route> {
        let inner = self.lock_inner()?;
        if inner.fenced {
            return Ok(Route::Fenced);
        }
        let now = self.clock.now_ms();
        if let Some(lease) = self.leases.get_lease(room)? {
            if !lease.is_expired(now) {
                match &lease.phase {
                    LeasePhase::Migrating { from, to, .. } => {
                        return Ok(Route::Migrating {
                            from: from.clone(),
                            to: to.clone(),
                        });
                    }
                    LeasePhase::Active => {
                        if inner.live.iter().any(|node| node == &lease.owner) {
                            if lease.owner == self.id {
                                return Ok(Route::Local {
                                    fence: lease.fence,
                                    epoch: lease.epoch,
                                });
                            }
                            return Ok(Route::Remote {
                                node: lease.owner.clone(),
                                fence: lease.fence,
                                epoch: lease.epoch,
                            });
                        }
                    }
                }
            }
        }
        match inner.ring.owner(room) {
            Some(preferred) => Ok(Route::Unassigned { preferred }),
            None => Err(ClusterError::NoLiveNodes),
        }
    }

    /// Apply a write with an explicit fence, skipping routing. Used to prove
    /// that stale owners cannot mutate a room after a fence bump.
    pub fn force_apply(
        &self,
        room: &RoomId,
        fence: Fence,
        command_id: u64,
        payload: Vec<u8>,
    ) -> Result<SubmitResult> {
        self.apply_local(room, fence, command_id, payload)
    }

    pub fn submit(&self, room: &RoomId, command_id: u64, payload: Vec<u8>) -> Result<SubmitResult> {
        self.poll()?;
        if self.is_fenced() {
            return Err(ClusterError::SplitBrain {
                live: self.live_count(),
                voters: self.config.voters,
            });
        }
        match self.resolve(room)? {
            Route::Fenced => Err(ClusterError::SplitBrain {
                live: self.live_count(),
                voters: self.config.voters,
            }),
            Route::Local { fence, .. } => self.apply_local(room, fence, command_id, payload),
            Route::Remote { node, fence, .. } => {
                self.forward_command(&node, room, command_id, Some(fence), payload)?;
                Ok(SubmitResult::Forwarded { to: node })
            }
            Route::Unassigned { preferred } => {
                if preferred == self.id {
                    let lease = self.claim_room(room)?;
                    self.apply_local(room, lease.fence, command_id, payload)
                } else {
                    self.forward_command(&preferred, room, command_id, None, payload)?;
                    Ok(SubmitResult::Forwarded { to: preferred })
                }
            }
            Route::Migrating { from, to } => Err(ClusterError::Migrating {
                room: room.clone(),
                from,
                to,
            }),
        }
    }

    pub fn take_remote_result(
        &self,
        room: &RoomId,
        command_id: u64,
    ) -> Result<Option<SubmitResult>> {
        let mut inner = self.lock_inner()?;
        if let Some(err) = inner.remote_errors.remove(&(room.clone(), command_id)) {
            return Err(err);
        }
        Ok(inner.remote_results.remove(&(room.clone(), command_id)))
    }

    /// Claim a room if this node is the consistent-hash owner or the lease is free
    /// after the previous owner died. Safe to call twice.
    pub fn claim_room(&self, room: &RoomId) -> Result<RoomLease> {
        self.poll()?;
        self.claim_room_locked(room)
    }

    pub fn handoff(&self, room: &RoomId, target: &NodeId) -> Result<()> {
        self.poll()?;
        if self.is_fenced() {
            return Err(ClusterError::SplitBrain {
                live: self.live_count(),
                voters: self.config.voters,
            });
        }
        if target == &self.id {
            return Ok(());
        }
        if !self.is_live(target)? {
            return Err(ClusterError::UnknownNode {
                node: target.clone(),
            });
        }
        let now = self.clock.now_ms();
        let lease = self
            .leases
            .get_lease(room)?
            .ok_or_else(|| ClusterError::UnknownRoom { room: room.clone() })?;
        match &lease.phase {
            LeasePhase::Active if lease.owner == self.id && !lease.is_expired(now) => {}
            LeasePhase::Migrating { from, to, .. } if from == &self.id && to == target => {
                self.freeze_and_offer(room, target)?;
                return Ok(());
            }
            LeasePhase::Active if lease.owner == *target => return Ok(()),
            _ => {
                return Err(ClusterError::NotOwner {
                    room: room.clone(),
                    owner: Some(lease.owner),
                })
            }
        }

        self.persist_local_snapshot(room)?;
        let migrating = RoomLease {
            phase: LeasePhase::Migrating {
                from: self.id.clone(),
                to: target.clone(),
                started_at_ms: now,
            },
            expires_at_ms: now + self.config.lease_ttl_ms,
            ..lease.clone()
        };
        if !self.leases.cas(room, Some(&lease), migrating)? {
            return Err(ClusterError::CasConflict { room: room.clone() });
        }
        self.freeze_and_offer(room, target)?;
        Ok(())
    }

    /// Move rooms whose consistent-hash owner is no longer this node.
    pub fn rebalance(&self) -> Result<Vec<(RoomId, NodeId)>> {
        self.poll()?;
        if self.is_fenced() {
            return Err(ClusterError::SplitBrain {
                live: self.live_count(),
                voters: self.config.voters,
            });
        }
        let owned = self.local_rooms();
        let mut moved = Vec::new();
        for room in owned {
            let preferred = {
                let inner = self.lock_inner()?;
                inner.ring.owner(&room)
            };
            if let Some(preferred) = preferred {
                if preferred != self.id {
                    self.handoff(&room, &preferred)?;
                    moved.push((room, preferred));
                }
            }
        }
        Ok(moved)
    }

    fn claim_room_locked(&self, room: &RoomId) -> Result<RoomLease> {
        if self.is_fenced() {
            return Err(ClusterError::SplitBrain {
                live: self.live_count(),
                voters: self.config.voters,
            });
        }
        for _ in 0..8 {
            let now = self.clock.now_ms();
            let current = self.leases.get_lease(room)?;
            if let Some(lease) = &current {
                if !lease.is_expired(now) {
                    match &lease.phase {
                        LeasePhase::Active if lease.owner == self.id => {
                            self.install_ownership(room, lease)?;
                            return Ok(lease.clone());
                        }
                        LeasePhase::Active if self.is_live(&lease.owner)? => {
                            return Ok(lease.clone());
                        }
                        LeasePhase::Migrating { to, .. } if to == &self.id => {
                            self.try_finish_as_target(room)?;
                            if let Some(updated) = self.leases.get_lease(room)? {
                                return Ok(updated);
                            }
                        }
                        LeasePhase::Migrating { .. } => return Ok(lease.clone()),
                        LeasePhase::Active => {}
                    }
                }
            }

            let preferred = {
                let inner = self.lock_inner()?;
                inner.ring.owner(room)
            }
            .ok_or(ClusterError::NoLiveNodes)?;
            if preferred != self.id {
                return Err(ClusterError::NotOwner {
                    room: room.clone(),
                    owner: Some(preferred),
                });
            }

            let next_fence = current.as_ref().map(|lease| lease.fence.0 + 1).unwrap_or(1);
            let next_epoch = current.as_ref().map(|lease| lease.epoch.0 + 1).unwrap_or(1);
            let next = RoomLease {
                room_id: room.clone(),
                owner: self.id.clone(),
                fence: Fence(next_fence),
                epoch: Epoch(next_epoch),
                expires_at_ms: now + self.config.lease_ttl_ms,
                phase: LeasePhase::Active,
            };
            if self.leases.cas(room, current.as_ref(), next.clone())? {
                self.install_ownership(room, &next)?;
                return Ok(next);
            }
        }
        Err(ClusterError::CasConflict { room: room.clone() })
    }

    fn apply_local(
        &self,
        room: &RoomId,
        presented: Fence,
        command_id: u64,
        payload: Vec<u8>,
    ) -> Result<SubmitResult> {
        if self.is_fenced() {
            return Err(ClusterError::SplitBrain {
                live: self.live_count(),
                voters: self.config.voters,
            });
        }
        let now = self.clock.now_ms();
        let lease = self
            .leases
            .get_lease(room)?
            .ok_or_else(|| ClusterError::UnknownRoom { room: room.clone() })?;
        if lease.is_expired(now) || lease.owner != self.id {
            return Err(ClusterError::StaleFence {
                room: room.clone(),
                presented,
                current: lease.fence,
            });
        }
        if let LeasePhase::Migrating { from, to, .. } = lease.phase.clone() {
            return Err(ClusterError::Migrating {
                room: room.clone(),
                from,
                to,
            });
        }
        if lease.fence != presented {
            return Err(ClusterError::StaleFence {
                room: room.clone(),
                presented,
                current: lease.fence,
            });
        }

        let result = {
            let mut inner = self.lock_inner()?;
            let local = inner
                .local_rooms
                .get_mut(room)
                .ok_or_else(|| ClusterError::UnknownRoom { room: room.clone() })?;
            if local.frozen {
                return Err(ClusterError::Migrating {
                    room: room.clone(),
                    from: self.id.clone(),
                    to: self.id.clone(),
                });
            }
            if local.fence != presented {
                return Err(ClusterError::StaleFence {
                    room: room.clone(),
                    presented,
                    current: local.fence,
                });
            }
            if local.applied.contains(&command_id) {
                SubmitResult::Duplicate {
                    fence: local.fence,
                    log_len: local.log.len(),
                }
            } else {
                local.applied.insert(command_id);
                local.log.push(payload);
                SubmitResult::Applied {
                    fence: local.fence,
                    log_len: local.log.len(),
                }
            }
        };
        self.persist_local_snapshot(room)?;
        Ok(result)
    }

    fn refresh_membership(&self) -> Result<()> {
        let now = self.clock.now_ms();
        self.membership.heartbeat(&self.id, now, self.generation)?;
        let records = self.membership.members()?;
        let live_records: Vec<MemberRecord> = records
            .into_iter()
            .filter(|record| record.is_live(now, self.config.heartbeat_ttl_ms))
            .collect();
        let live: Vec<NodeId> = live_records
            .iter()
            .map(|record| record.node_id.clone())
            .collect();
        let mut inner = self.lock_inner()?;
        inner.live = live.clone();
        inner.ring = HashRing::new(&live, self.config.vnode_count);
        if live.len() < self.config.majority() {
            inner.fenced = true;
            for room in inner.local_rooms.values_mut() {
                room.frozen = true;
            }
        } else {
            inner.fenced = false;
        }
        Ok(())
    }

    fn drain_inbox(&self) -> Result<()> {
        let messages = self.inbox.drain()?;
        for message in messages {
            self.handle_message(message)?;
        }
        Ok(())
    }

    fn handle_message(&self, message: BusMessage) -> Result<()> {
        match message.kind {
            MessageKind::Command {
                room,
                command_id,
                fence,
            } => self.handle_command(message.from, room, command_id, fence, message.payload),
            MessageKind::CommandAck {
                room,
                command_id,
                fence,
                log_len,
                duplicate,
            } => {
                let mut inner = self.lock_inner()?;
                let result = if duplicate {
                    SubmitResult::Duplicate { fence, log_len }
                } else {
                    SubmitResult::Applied { fence, log_len }
                };
                inner.remote_results.insert((room, command_id), result);
                Ok(())
            }
            MessageKind::CommandNack {
                room,
                command_id,
                reason,
            } => {
                let mut inner = self.lock_inner()?;
                inner
                    .remote_errors
                    .insert((room, command_id), ClusterError::Retry { reason });
                Ok(())
            }
            MessageKind::ClaimRequest { room } => {
                let _ = self.claim_room_locked(&room);
                Ok(())
            }
            MessageKind::HandoffOffer { snapshot, to } => {
                if to != self.id {
                    return Ok(());
                }
                self.handle_handoff_offer(snapshot)
            }
            MessageKind::HandoffAccept { room, .. } => self.try_finish_as_source(&room),
            MessageKind::HandoffComplete { room, fence, owner } => {
                self.handle_handoff_complete(room, fence, owner)
            }
            MessageKind::RoomEvent { .. } => Ok(()),
        }
    }

    fn handle_command(
        &self,
        from: NodeId,
        room: RoomId,
        command_id: u64,
        fence: Option<Fence>,
        payload: Vec<u8>,
    ) -> Result<()> {
        if self.is_fenced() {
            return self.nack(&from, &room, command_id, "split-brain fence");
        }
        let applied = match self.resolve(&room)? {
            Route::Local { fence: current, .. } => {
                self.apply_local(&room, fence.unwrap_or(current), command_id, payload)
            }
            Route::Unassigned { preferred } if preferred == self.id => {
                match self.claim_room_locked(&room) {
                    Ok(lease) => self.apply_local(&room, lease.fence, command_id, payload),
                    Err(err) => Err(err),
                }
            }
            Route::Remote { node, .. } => {
                self.forward_command(&node, &room, command_id, fence, payload)?;
                return Ok(());
            }
            Route::Migrating { from: src, to } => Err(ClusterError::Migrating {
                room: room.clone(),
                from: src,
                to,
            }),
            other => Err(ClusterError::Retry {
                reason: format!("cannot apply on {} ({other:?})", self.id),
            }),
        };
        match applied {
            Ok(SubmitResult::Applied { fence, log_len }) => {
                self.ack(&from, &room, command_id, fence, log_len, false)
            }
            Ok(SubmitResult::Duplicate { fence, log_len }) => {
                self.ack(&from, &room, command_id, fence, log_len, true)
            }
            Ok(SubmitResult::Forwarded { .. }) => Ok(()),
            Err(err) => self.nack(&from, &room, command_id, &err.to_string()),
        }
    }

    fn handle_handoff_offer(&self, snapshot: RoomSnapshot) -> Result<()> {
        if self.is_fenced() {
            return Ok(());
        }
        let room = snapshot.room_id.clone();
        {
            let mut inner = self.lock_inner()?;
            inner
                .local_rooms
                .entry(room.clone())
                .and_modify(|local| {
                    if snapshot.fence >= local.fence {
                        *local = LocalRoom::from_snapshot(&snapshot);
                        local.frozen = true;
                    }
                })
                .or_insert_with(|| {
                    let mut local = LocalRoom::from_snapshot(&snapshot);
                    local.frozen = true;
                    local
                });
        }
        self.snapshots.put(snapshot.clone())?;
        self.publish(
            Topic::Node(snapshot.owner.clone()),
            MessageKind::HandoffAccept {
                room: room.clone(),
                fence: snapshot.fence,
            },
            Vec::new(),
        )?;
        self.try_finish_as_target(&room)
    }

    fn handle_handoff_complete(&self, room: RoomId, fence: Fence, owner: NodeId) -> Result<()> {
        let mut inner = self.lock_inner()?;
        if owner == self.id {
            if let Some(local) = inner.local_rooms.get_mut(&room) {
                local.fence = fence;
                local.frozen = false;
            }
        } else {
            inner.local_rooms.remove(&room);
        }
        Ok(())
    }

    fn freeze_and_offer(&self, room: &RoomId, target: &NodeId) -> Result<()> {
        let snapshot = {
            let mut inner = self.lock_inner()?;
            let local = inner
                .local_rooms
                .get_mut(room)
                .ok_or_else(|| ClusterError::UnknownRoom { room: room.clone() })?;
            local.frozen = true;
            local.snapshot(room.clone(), self.id.clone())
        };
        self.snapshots.put(snapshot.clone())?;
        self.publish(
            Topic::Node(target.clone()),
            MessageKind::HandoffOffer {
                snapshot,
                to: target.clone(),
            },
            Vec::new(),
        )
    }

    fn try_finish_as_source(&self, room: &RoomId) -> Result<()> {
        let now = self.clock.now_ms();
        let Some(lease) = self.leases.get_lease(room)? else {
            return Ok(());
        };
        let LeasePhase::Migrating { from, to, .. } = lease.phase.clone() else {
            if lease.owner != self.id {
                self.lock_inner()?.local_rooms.remove(room);
            }
            return Ok(());
        };
        if from != self.id {
            return Ok(());
        }
        let next = RoomLease {
            owner: to.clone(),
            fence: Fence(lease.fence.0 + 1),
            epoch: Epoch(lease.epoch.0 + 1),
            expires_at_ms: now + self.config.lease_ttl_ms,
            phase: LeasePhase::Active,
            room_id: room.clone(),
        };
        if self.leases.cas(room, Some(&lease), next.clone())? {
            self.lock_inner()?.local_rooms.remove(room);
            if let Some(mut snapshot) = self.snapshots.get_snapshot(room)? {
                snapshot.owner = to.clone();
                snapshot.fence = next.fence;
                snapshot.epoch = next.epoch;
                self.snapshots.put(snapshot)?;
            }
            self.publish(
                Topic::Node(to),
                MessageKind::HandoffComplete {
                    room: room.clone(),
                    fence: next.fence,
                    owner: next.owner,
                },
                Vec::new(),
            )?;
        }
        Ok(())
    }

    fn try_finish_as_target(&self, room: &RoomId) -> Result<()> {
        let now = self.clock.now_ms();
        let Some(lease) = self.leases.get_lease(room)? else {
            return Ok(());
        };
        match lease.phase.clone() {
            LeasePhase::Active if lease.owner == self.id => {
                let mut inner = self.lock_inner()?;
                if let Some(local) = inner.local_rooms.get_mut(room) {
                    local.fence = lease.fence;
                    local.epoch = lease.epoch;
                    local.frozen = false;
                }
                Ok(())
            }
            LeasePhase::Migrating { from, to, .. } if to == self.id => {
                let next = RoomLease {
                    owner: self.id.clone(),
                    fence: Fence(lease.fence.0 + 1),
                    epoch: Epoch(lease.epoch.0 + 1),
                    expires_at_ms: now + self.config.lease_ttl_ms,
                    phase: LeasePhase::Active,
                    room_id: room.clone(),
                };
                if self.leases.cas(room, Some(&lease), next.clone())? {
                    {
                        let mut inner = self.lock_inner()?;
                        if let Some(local) = inner.local_rooms.get_mut(room) {
                            local.fence = next.fence;
                            local.epoch = next.epoch;
                            local.frozen = false;
                        }
                    }
                    if let Some(mut snapshot) = self.snapshots.get_snapshot(room)? {
                        snapshot.owner = self.id.clone();
                        snapshot.fence = next.fence;
                        snapshot.epoch = next.epoch;
                        self.snapshots.put(snapshot)?;
                    }
                    self.publish(
                        Topic::Node(from),
                        MessageKind::HandoffComplete {
                            room: room.clone(),
                            fence: next.fence,
                            owner: self.id.clone(),
                        },
                        Vec::new(),
                    )?;
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn renew_owned_leases(&self) -> Result<()> {
        let now = self.clock.now_ms();
        let rooms = self.local_rooms();
        for room in rooms {
            let Some(lease) = self.leases.get_lease(&room)? else {
                continue;
            };
            if lease.owner != self.id {
                continue;
            }
            if !matches!(lease.phase, LeasePhase::Active) {
                continue;
            }
            let next = RoomLease {
                expires_at_ms: now + self.config.lease_ttl_ms,
                ..lease.clone()
            };
            if next != lease {
                let _ = self.leases.cas(&room, Some(&lease), next)?;
            }
        }
        Ok(())
    }

    fn reconcile_local_rooms(&self) -> Result<()> {
        let now = self.clock.now_ms();
        let rooms = self.local_rooms();
        for room in rooms {
            let lease = self.leases.get_lease(&room)?;
            match lease {
                Some(lease)
                    if lease.owner == self.id
                        && !lease.is_expired(now)
                        && matches!(lease.phase, LeasePhase::Active) =>
                {
                    let mut inner = self.lock_inner()?;
                    let fenced = inner.fenced;
                    if let Some(local) = inner.local_rooms.get_mut(&room) {
                        if local.fence < lease.fence {
                            local.fence = lease.fence;
                            local.epoch = lease.epoch;
                        }
                        if !fenced {
                            local.frozen = false;
                        }
                    }
                }
                Some(lease)
                    if matches!(
                        &lease.phase,
                        LeasePhase::Migrating { from, to, .. } if from == &self.id || to == &self.id
                    ) => {}
                _ => {
                    self.lock_inner()?.local_rooms.remove(&room);
                }
            }
        }

        for lease in self.leases.list()? {
            if lease.owner == self.id
                && !lease.is_expired(now)
                && matches!(lease.phase, LeasePhase::Active)
                && !self.local_rooms().iter().any(|room| room == &lease.room_id)
            {
                self.install_ownership(&lease.room_id, &lease)?;
            }
        }
        Ok(())
    }

    fn reconcile_migrations(&self) -> Result<()> {
        let now = self.clock.now_ms();
        for lease in self.leases.list()? {
            let LeasePhase::Migrating {
                from,
                to,
                started_at_ms,
            } = lease.phase.clone()
            else {
                continue;
            };
            if from == self.id {
                if self.is_live(&to)? {
                    self.freeze_and_offer(&lease.room_id, &to)?;
                } else if now.saturating_sub(started_at_ms) >= self.config.migration_timeout_ms {
                    self.abort_migration(&lease)?;
                }
            }
            if to == self.id {
                if self.lock_inner()?.local_rooms.contains_key(&lease.room_id) {
                    self.try_finish_as_target(&lease.room_id)?;
                } else if let Some(snapshot) = self.snapshots.get_snapshot(&lease.room_id)? {
                    self.handle_handoff_offer(snapshot)?;
                }
            }
        }
        Ok(())
    }

    fn abort_migration(&self, lease: &RoomLease) -> Result<()> {
        let now = self.clock.now_ms();
        let next = RoomLease {
            owner: self.id.clone(),
            fence: Fence(lease.fence.0 + 1),
            epoch: lease.epoch,
            expires_at_ms: now + self.config.lease_ttl_ms,
            phase: LeasePhase::Active,
            room_id: lease.room_id.clone(),
        };
        if self.leases.cas(&lease.room_id, Some(lease), next.clone())? {
            let mut inner = self.lock_inner()?;
            if let Some(local) = inner.local_rooms.get_mut(&lease.room_id) {
                local.fence = next.fence;
                local.frozen = false;
            }
        }
        Ok(())
    }

    fn install_ownership(&self, room: &RoomId, lease: &RoomLease) -> Result<()> {
        let snapshot = self.snapshots.get_snapshot(room)?;
        let mut inner = self.lock_inner()?;
        {
            let local = inner.local_rooms.entry(room.clone()).or_insert_with(|| {
                snapshot
                    .as_ref()
                    .map(LocalRoom::from_snapshot)
                    .unwrap_or(LocalRoom {
                        fence: lease.fence,
                        epoch: lease.epoch,
                        frozen: false,
                        log: Vec::new(),
                        applied: HashSet::new(),
                    })
            });
            if let Some(snapshot) = snapshot {
                if snapshot.log.len() > local.log.len() {
                    *local = LocalRoom::from_snapshot(&snapshot);
                }
            }
            local.fence = lease.fence;
            local.epoch = lease.epoch;
        }
        let fenced = inner.fenced;
        if let Some(local) = inner.local_rooms.get_mut(room) {
            local.frozen = fenced;
        }
        Ok(())
    }

    fn persist_local_snapshot(&self, room: &RoomId) -> Result<()> {
        let snapshot = {
            let inner = self.lock_inner()?;
            inner
                .local_rooms
                .get(room)
                .map(|local| local.snapshot(room.clone(), self.id.clone()))
        };
        if let Some(snapshot) = snapshot {
            self.snapshots.put(snapshot)?;
        }
        Ok(())
    }

    fn forward_command(
        &self,
        to: &NodeId,
        room: &RoomId,
        command_id: u64,
        fence: Option<Fence>,
        payload: Vec<u8>,
    ) -> Result<()> {
        self.publish(
            Topic::Node(to.clone()),
            MessageKind::Command {
                room: room.clone(),
                command_id,
                fence,
            },
            payload,
        )
    }

    fn ack(
        &self,
        to: &NodeId,
        room: &RoomId,
        command_id: u64,
        fence: Fence,
        log_len: usize,
        duplicate: bool,
    ) -> Result<()> {
        if to == &self.id {
            return Ok(());
        }
        self.publish(
            Topic::Node(to.clone()),
            MessageKind::CommandAck {
                room: room.clone(),
                command_id,
                fence,
                log_len,
                duplicate,
            },
            Vec::new(),
        )
    }

    fn nack(&self, to: &NodeId, room: &RoomId, command_id: u64, reason: &str) -> Result<()> {
        if to == &self.id {
            return Ok(());
        }
        self.publish(
            Topic::Node(to.clone()),
            MessageKind::CommandNack {
                room: room.clone(),
                command_id,
                reason: reason.to_string(),
            },
            Vec::new(),
        )
    }

    fn publish(&self, topic: Topic, kind: MessageKind, payload: Vec<u8>) -> Result<()> {
        let id = {
            let mut inner = self.lock_inner()?;
            let seq = inner.next_seq;
            inner.next_seq += 1;
            MessageId {
                node: self.id.clone(),
                seq,
            }
        };
        self.bus.publish(BusMessage {
            id,
            from: self.id.clone(),
            topic,
            kind,
            payload,
        })
    }

    fn fence_self(&self) -> Result<()> {
        let mut inner = self.lock_inner()?;
        inner.fenced = true;
        inner.live = vec![self.id.clone()];
        for room in inner.local_rooms.values_mut() {
            room.frozen = true;
        }
        Ok(())
    }

    fn is_live(&self, node: &NodeId) -> Result<bool> {
        let inner = self.lock_inner()?;
        Ok(inner.live.iter().any(|live| live == node))
    }

    fn live_count(&self) -> usize {
        self.lock_inner().map(|inner| inner.live.len()).unwrap_or(0)
    }

    fn lock_inner(&self) -> Result<std::sync::MutexGuard<'_, NodeInner>> {
        self.inner.lock().map_err(|_| ClusterError::Transport {
            reason: "node lock poisoned".into(),
        })
    }
}
