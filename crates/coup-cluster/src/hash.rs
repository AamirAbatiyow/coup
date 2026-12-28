use crate::types::{NodeId, RoomId};
use std::collections::BTreeMap;

/// SplitMix64 finalizer so nearby keys do not land on nearby ring slots.
fn mix64(mut value: u64) -> u64 {
    value ^= value >> 30;
    value = value.wrapping_mul(0xbf58476d1ce4e5b9);
    value ^= value >> 27;
    value = value.wrapping_mul(0x94d049bb133111eb);
    value ^= value >> 31;
    value
}

/// Stable FNV-1a 64-bit hash with a SplitMix64 mix. Independent of Rust's
/// randomized hasher, and suitable for consistent-hash placement.
pub fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf29ce484222325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    mix64(hash)
}

/// Consistent-hash ring with virtual nodes.
#[derive(Clone, Debug, Default)]
pub struct HashRing {
    vnodes: usize,
    ring: BTreeMap<u64, NodeId>,
    members: Vec<NodeId>,
}

impl HashRing {
    pub fn new(members: &[NodeId], vnodes: usize) -> Self {
        let mut ring = Self {
            vnodes: vnodes.max(1),
            ring: BTreeMap::new(),
            members: Vec::new(),
        };
        let mut sorted = members.to_vec();
        sorted.sort();
        sorted.dedup();
        for member in sorted {
            ring.insert(member);
        }
        ring
    }

    pub fn members(&self) -> &[NodeId] {
        &self.members
    }

    pub fn insert(&mut self, node: NodeId) {
        if self.members.iter().any(|m| m == &node) {
            return;
        }
        for i in 0..self.vnodes {
            let key = format!("{}#{i}", node.as_str());
            let mut slot = fnv1a64(key.as_bytes());
            // Resolve the rare vnode collision by linear probe so every replica lands.
            while self.ring.contains_key(&slot) {
                slot = slot.wrapping_add(1);
            }
            self.ring.insert(slot, node.clone());
        }
        self.members.push(node);
        self.members.sort();
    }

    pub fn remove(&mut self, node: &NodeId) {
        self.ring.retain(|_, owner| owner != node);
        self.members.retain(|member| member != node);
    }

    pub fn owner(&self, room: &RoomId) -> Option<NodeId> {
        if self.ring.is_empty() {
            return None;
        }
        let hash = fnv1a64(room.as_str().as_bytes());
        self.ring
            .range(hash..)
            .next()
            .or_else(|| self.ring.iter().next())
            .map(|(_, node)| node.clone())
    }

    pub fn contains(&self, node: &NodeId) -> bool {
        self.members.iter().any(|member| member == node)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nodes(ids: &[&str]) -> Vec<NodeId> {
        ids.iter().map(|id| NodeId::new(*id)).collect()
    }

    #[test]
    fn hash_is_stable_for_same_input() {
        assert_eq!(fnv1a64(b"room-ABCD"), fnv1a64(b"room-ABCD"));
        assert_ne!(fnv1a64(b"room-ABCD"), fnv1a64(b"room-ABCE"));
    }

    #[test]
    fn owner_is_deterministic_and_sticky_across_rebuilds() {
        let members = nodes(&["n1", "n2", "n3"]);
        let a = HashRing::new(&members, 64);
        let b = HashRing::new(&members, 64);
        for i in 0..200 {
            let room = RoomId::new(format!("R{i:03}"));
            assert_eq!(a.owner(&room), b.owner(&room));
            assert!(a.owner(&room).is_some());
        }
    }

    #[test]
    fn rooms_spread_across_every_member() {
        let ring = HashRing::new(&nodes(&["n1", "n2", "n3"]), 128);
        let mut counts = std::collections::BTreeMap::new();
        for i in 0..900 {
            let owner = ring.owner(&RoomId::new(format!("room-{i}"))).unwrap();
            *counts.entry(owner).or_insert(0usize) += 1;
        }
        assert_eq!(
            counts.len(),
            3,
            "every node should own some rooms: {counts:?}"
        );
        for count in counts.values() {
            assert!(
                *count > 150,
                "placement should not starve a node: {counts:?}"
            );
        }
    }

    #[test]
    fn adding_a_node_moves_only_a_fraction_of_rooms() {
        let before = HashRing::new(&nodes(&["n1", "n2", "n3"]), 128);
        let after = HashRing::new(&nodes(&["n1", "n2", "n3", "n4"]), 128);
        let mut moved = 0;
        let total = 1_000;
        for i in 0..total {
            let room = RoomId::new(format!("room-{i}"));
            if before.owner(&room) != after.owner(&room) {
                moved += 1;
            }
        }
        assert!(moved > 0, "new node should take some rooms");
        assert!(
            moved < total / 2,
            "consistent hashing should not remap most rooms, moved {moved}"
        );
    }

    #[test]
    fn empty_ring_has_no_owner() {
        let ring = HashRing::new(&[], 8);
        assert_eq!(ring.owner(&RoomId::new("ABCD")), None);
    }
}
