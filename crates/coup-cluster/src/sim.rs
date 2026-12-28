use crate::bus::{ClusterBus, MemoryBus, PartitionedBus};
use crate::clock::{Clock, ManualClock};
use crate::error::{ClusterError, Result};
use crate::node::ClusterNode;
use crate::store::{LeaseStore, MembershipStore, MemoryStores, PartitionGuard, SnapshotStore};
use crate::types::{ClusterConfig, NodeId, RoomId, RoomLease, SubmitResult};
use std::collections::{BTreeMap, HashSet};
use std::sync::{Arc, Mutex};

/// Deterministic multi-node cluster used by integration tests.
pub struct ClusterSim {
    clock: Arc<ManualClock>,
    stores: MemoryStores,
    bus: MemoryBus,
    isolated: Arc<Mutex<HashSet<NodeId>>>,
    nodes: BTreeMap<NodeId, ClusterNode>,
    generations: BTreeMap<NodeId, u64>,
    config: ClusterConfig,
}

impl ClusterSim {
    pub fn boot(node_ids: &[&str]) -> Result<Self> {
        let clock = Arc::new(ManualClock::new(10_000));
        let stores = MemoryStores::new();
        let bus = MemoryBus::new();
        let isolated = Arc::new(Mutex::new(HashSet::new()));
        let config = ClusterConfig {
            voters: node_ids.len().max(1),
            ..ClusterConfig::default()
        };
        let mut sim = Self {
            clock,
            stores,
            bus,
            isolated,
            nodes: BTreeMap::new(),
            generations: BTreeMap::new(),
            config,
        };
        for id in node_ids {
            sim.add_node(id)?;
        }
        sim.pump()?;
        Ok(sim)
    }

    pub fn clock(&self) -> &ManualClock {
        &self.clock
    }

    pub fn node_ids(&self) -> Vec<NodeId> {
        self.nodes.keys().cloned().collect()
    }

    pub fn node(&self, id: &str) -> Result<&ClusterNode> {
        self.nodes
            .get(&NodeId::new(id))
            .ok_or_else(|| ClusterError::UnknownNode {
                node: NodeId::new(id),
            })
    }

    pub fn add_node(&mut self, id: &str) -> Result<()> {
        let node_id = NodeId::new(id);
        let generation = self.generations.get(&node_id).copied().unwrap_or(0) + 1;
        self.generations.insert(node_id.clone(), generation);
        let isolated_flag = {
            let isolated = Arc::clone(&self.isolated);
            let node_id = node_id.clone();
            Arc::new(move || {
                isolated
                    .lock()
                    .map(|set| set.contains(&node_id))
                    .unwrap_or(true)
            }) as Arc<dyn Fn() -> bool + Send + Sync>
        };
        let bus: Arc<dyn ClusterBus> = Arc::new(PartitionedBus::new(
            self.bus.clone(),
            node_id.clone(),
            Arc::clone(&isolated_flag),
        ));
        let membership: Arc<dyn MembershipStore> = Arc::new(PartitionGuard::new(
            self.stores.clone(),
            node_id.clone(),
            Arc::clone(&isolated_flag),
        ));
        let leases: Arc<dyn LeaseStore> = Arc::new(PartitionGuard::new(
            self.stores.clone(),
            node_id.clone(),
            Arc::clone(&isolated_flag),
        ));
        let snapshots: Arc<dyn SnapshotStore> = Arc::new(PartitionGuard::new(
            self.stores.clone(),
            node_id.clone(),
            Arc::clone(&isolated_flag),
        ));
        let mut node = ClusterNode::new(
            node_id.clone(),
            generation,
            self.config.clone(),
            crate::node::NodeDeps {
                clock: self.clock.clone() as Arc<dyn Clock>,
                bus,
                membership,
                leases,
                snapshots,
            },
        )?;
        node.set_voters(self.config.voters);
        node.start()?;
        self.nodes.insert(node_id, node);
        self.sync_voters();
        self.pump()?;
        Ok(())
    }

    pub fn isolate(&mut self, id: &str) -> Result<()> {
        self.isolated
            .lock()
            .map_err(|_| ClusterError::Transport {
                reason: "isolate lock poisoned".into(),
            })?
            .insert(NodeId::new(id));
        Ok(())
    }

    pub fn heal(&mut self, id: &str) -> Result<()> {
        self.isolated
            .lock()
            .map_err(|_| ClusterError::Transport {
                reason: "heal lock poisoned".into(),
            })?
            .remove(&NodeId::new(id));
        Ok(())
    }

    pub fn crash(&mut self, id: &str) -> Result<()> {
        let node_id = NodeId::new(id);
        if let Some(node) = self.nodes.remove(&node_id) {
            let _ = node.leave();
        }
        Ok(())
    }

    /// Drop a node without a leave heartbeat, so peers must wait out TTL.
    pub fn kill(&mut self, id: &str) -> Result<()> {
        self.nodes.remove(&NodeId::new(id));
        Ok(())
    }

    pub fn restart(&mut self, id: &str) -> Result<()> {
        self.crash(id)?;
        self.heal(id)?;
        self.add_node(id)
    }

    pub fn advance(&mut self, delta_ms: u64) -> Result<()> {
        self.clock.advance(delta_ms);
        self.pump()
    }

    pub fn pump(&mut self) -> Result<()> {
        let mut last_published = self.bus.published()?.len();
        for _ in 0..24 {
            let ids: Vec<NodeId> = self.nodes.keys().cloned().collect();
            for id in ids {
                if let Some(node) = self.nodes.get(&id) {
                    node.poll()?;
                }
            }
            let published = self.bus.published()?.len();
            if published == last_published {
                break;
            }
            last_published = published;
        }
        Ok(())
    }

    pub fn submit(
        &mut self,
        via: &str,
        room: &str,
        command_id: u64,
        payload: &[u8],
    ) -> Result<SubmitResult> {
        let room_id = RoomId::new(room);
        let result = self
            .node(via)?
            .submit(&room_id, command_id, payload.to_vec())?;
        match result {
            SubmitResult::Forwarded { .. } => {
                self.pump()?;
                self.node(via)?
                    .take_remote_result(&room_id, command_id)?
                    .ok_or_else(|| ClusterError::Retry {
                        reason: format!("no ack for {room} command {command_id}"),
                    })
            }
            other => {
                self.pump()?;
                Ok(other)
            }
        }
    }

    pub fn claim(&mut self, via: &str, room: &str) -> Result<RoomLease> {
        let lease = self.node(via)?.claim_room(&RoomId::new(room))?;
        self.pump()?;
        Ok(lease)
    }

    pub fn handoff(&mut self, room: &str, from: &str, to: &str) -> Result<()> {
        self.node(from)?
            .handoff(&RoomId::new(room), &NodeId::new(to))?;
        self.pump()?;
        Ok(())
    }

    pub fn lease(&self, room: &str) -> Result<Option<RoomLease>> {
        self.stores.get_lease(&RoomId::new(room))
    }

    pub fn owner_of(&self, room: &str) -> Result<Option<NodeId>> {
        Ok(self.lease(room)?.map(|lease| lease.owner))
    }

    pub fn log_on(&self, node: &str, room: &str) -> Result<Option<Vec<Vec<u8>>>> {
        Ok(self.node(node)?.room_log(&RoomId::new(room)))
    }

    pub fn live_members(&self) -> Result<Vec<NodeId>> {
        let now = self.clock.now_ms();
        Ok(self
            .stores
            .members()?
            .into_iter()
            .filter(|record| record.is_live(now, self.config.heartbeat_ttl_ms))
            .map(|record| record.node_id)
            .collect())
    }

    fn sync_voters(&mut self) {
        let voters = self.nodes.len().max(self.config.voters);
        self.config.voters = voters;
        for node in self.nodes.values_mut() {
            node.set_voters(voters);
        }
    }
}
