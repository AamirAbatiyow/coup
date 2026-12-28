//! Redis-ready adapter interface.
//!
//! The cluster talks to Redis through [`RedisTransport`]. A production process
//! can implement that trait with `redis-rs` (PUBLISH/SUBSCRIBE, GET, and a
//! compare-and-swap EVAL). Tests use [`RecordingRedis`] and never open a socket.
//!
//! Key layout (`prefix` defaults to `coup`):
//! - `{prefix}:member:{node}` — heartbeat JSON owned by that node
//! - `{prefix}:lease:{room}` — room lease JSON, updated with CAS
//! - `{prefix}:snap:{room}` — latest room snapshot JSON
//! - `{prefix}:node:{node}` — node inbox channel
//! - `{prefix}:room:{room}` — room event channel
//! - `{prefix}:broadcast` — cluster-wide channel

use crate::bus::{BusInbox, BusMessage, ClusterBus, Topic};
use crate::error::{ClusterError, Result};
use crate::store::{LeaseStore, MembershipStore, SnapshotStore};
use crate::types::{MemberRecord, NodeId, RoomId, RoomLease, RoomSnapshot};
use serde::de::DeserializeOwned;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Minimal Redis surface the adapter needs. No sockets are opened here.
pub trait RedisTransport: Send + Sync {
    fn publish(&self, channel: &str, payload: &[u8]) -> Result<()>;
    fn get(&self, key: &str) -> Result<Option<Vec<u8>>>;
    fn set(&self, key: &str, value: &[u8]) -> Result<()>;
    fn del(&self, key: &str) -> Result<()>;
    fn keys(&self, pattern: &str) -> Result<Vec<String>>;
    /// Write `next` only when the current value equals `expected`.
    /// `expected = None` means the key must be absent.
    fn cas(&self, key: &str, expected: Option<&[u8]>, next: &[u8]) -> Result<bool>;
}

#[derive(Clone, Debug)]
pub struct RedisConfig {
    pub url: String,
    pub prefix: String,
}

impl Default for RedisConfig {
    fn default() -> Self {
        Self {
            url: "redis://127.0.0.1:6379".into(),
            prefix: "coup".into(),
        }
    }
}

impl RedisConfig {
    pub fn member_key(&self, node: &NodeId) -> String {
        format!("{}:member:{}", self.prefix, node.as_str())
    }

    pub fn member_pattern(&self) -> String {
        format!("{}:member:*", self.prefix)
    }

    pub fn lease_key(&self, room: &RoomId) -> String {
        format!("{}:lease:{}", self.prefix, room.as_str())
    }

    pub fn lease_pattern(&self) -> String {
        format!("{}:lease:*", self.prefix)
    }

    pub fn snapshot_key(&self, room: &RoomId) -> String {
        format!("{}:snap:{}", self.prefix, room.as_str())
    }

    pub fn channel_for(&self, topic: &Topic) -> String {
        match topic {
            Topic::Node(node) => format!("{}:node:{}", self.prefix, node.as_str()),
            Topic::Room(room) => format!("{}:room:{}", self.prefix, room.as_str()),
            Topic::Broadcast => format!("{}:broadcast", self.prefix),
        }
    }
}

fn encode<T: Serialize>(value: &T) -> Result<Vec<u8>> {
    serde_json::to_vec(value).map_err(|err| ClusterError::Codec {
        reason: err.to_string(),
    })
}

fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T> {
    serde_json::from_slice(bytes).map_err(|err| ClusterError::Codec {
        reason: err.to_string(),
    })
}

/// Membership, lease, and snapshot stores over a Redis transport.
#[derive(Clone)]
pub struct RedisStores<T> {
    transport: T,
    config: RedisConfig,
}

impl<T> RedisStores<T> {
    pub fn new(transport: T, config: RedisConfig) -> Self {
        Self { transport, config }
    }

    pub fn config(&self) -> &RedisConfig {
        &self.config
    }
}

impl<T: RedisTransport> MembershipStore for RedisStores<T> {
    fn heartbeat(&self, node: &NodeId, now_ms: u64, generation: u64) -> Result<()> {
        let key = self.config.member_key(node);
        if let Some(existing) = self.transport.get(&key)? {
            let record: MemberRecord = decode(&existing)?;
            if record.generation > generation {
                return Ok(());
            }
        }
        let record = MemberRecord {
            node_id: node.clone(),
            last_heartbeat_ms: now_ms,
            generation,
        };
        self.transport.set(&key, &encode(&record)?)
    }

    fn leave(&self, node: &NodeId) -> Result<()> {
        self.transport.del(&self.config.member_key(node))
    }

    fn get_member(&self, node: &NodeId) -> Result<Option<MemberRecord>> {
        match self.transport.get(&self.config.member_key(node))? {
            Some(bytes) => Ok(Some(decode(&bytes)?)),
            None => Ok(None),
        }
    }

    fn members(&self) -> Result<Vec<MemberRecord>> {
        let mut members: Vec<MemberRecord> = Vec::new();
        for key in self.transport.keys(&self.config.member_pattern())? {
            if let Some(bytes) = self.transport.get(&key)? {
                members.push(decode(&bytes)?);
            }
        }
        members.sort_by(|a, b| a.node_id.cmp(&b.node_id));
        Ok(members)
    }
}

impl<T: RedisTransport> LeaseStore for RedisStores<T> {
    fn get_lease(&self, room: &RoomId) -> Result<Option<RoomLease>> {
        match self.transport.get(&self.config.lease_key(room))? {
            Some(bytes) => Ok(Some(decode(&bytes)?)),
            None => Ok(None),
        }
    }

    fn cas(&self, room: &RoomId, expected: Option<&RoomLease>, next: RoomLease) -> Result<bool> {
        let expected_bytes = match expected {
            Some(lease) => Some(encode(lease)?),
            None => None,
        };
        let next_bytes = encode(&next)?;
        self.transport.cas(
            &self.config.lease_key(room),
            expected_bytes.as_deref(),
            &next_bytes,
        )
    }

    fn list(&self) -> Result<Vec<RoomLease>> {
        let mut leases: Vec<RoomLease> = Vec::new();
        for key in self.transport.keys(&self.config.lease_pattern())? {
            if let Some(bytes) = self.transport.get(&key)? {
                leases.push(decode(&bytes)?);
            }
        }
        leases.sort_by(|a, b| a.room_id.cmp(&b.room_id));
        Ok(leases)
    }
}

impl<T: RedisTransport> SnapshotStore for RedisStores<T> {
    fn put(&self, snapshot: RoomSnapshot) -> Result<()> {
        self.transport.set(
            &self.config.snapshot_key(&snapshot.room_id),
            &encode(&snapshot)?,
        )
    }

    fn get_snapshot(&self, room: &RoomId) -> Result<Option<RoomSnapshot>> {
        match self.transport.get(&self.config.snapshot_key(room))? {
            Some(bytes) => Ok(Some(decode(&bytes)?)),
            None => Ok(None),
        }
    }
}

/// Pub/sub adapter. Delivery still uses a local inbox; a live transport would
/// feed that inbox from SUBSCRIBE. [`RecordingRedis`] loops published payloads
/// back into local subscribers so the adapter can be tested without Redis.
#[derive(Clone)]
pub struct RedisBus<T> {
    transport: T,
    config: RedisConfig,
    local: Arc<Mutex<HashMap<String, Vec<BusInbox>>>>,
}

impl<T> RedisBus<T> {
    pub fn new(transport: T, config: RedisConfig) -> Self {
        Self {
            transport,
            config,
            local: Arc::new(Mutex::new(HashMap::new())),
        }
    }
}

impl<T: RedisTransport> ClusterBus for RedisBus<T> {
    fn publish(&self, message: BusMessage) -> Result<()> {
        let channel = self.config.channel_for(&message.topic);
        let payload = encode(&message)?;
        self.transport.publish(&channel, &payload)?;
        if let Ok(local) = self.local.lock() {
            if let Some(subs) = local.get(&channel) {
                for inbox in subs {
                    inbox.push(message.clone())?;
                }
            }
            if message.topic != Topic::Broadcast {
                let broadcast = self.config.channel_for(&Topic::Broadcast);
                if let Some(subs) = local.get(&broadcast) {
                    for inbox in subs {
                        inbox.push(message.clone())?;
                    }
                }
            }
        }
        Ok(())
    }

    fn subscribe(&self, _subscriber: &NodeId, topic: Topic) -> Result<BusInbox> {
        let inbox = BusInbox::new();
        let channel = self.config.channel_for(&topic);
        self.local
            .lock()
            .map_err(|_| ClusterError::Transport {
                reason: "redis bus lock poisoned".into(),
            })?
            .entry(channel)
            .or_default()
            .push(inbox.clone());
        Ok(inbox)
    }
}

/// In-memory Redis stand-in that records commands and applies CAS locally.
#[derive(Clone, Default)]
pub struct RecordingRedis {
    inner: Arc<Mutex<RecordingState>>,
}

#[derive(Default)]
struct RecordingState {
    kv: HashMap<String, Vec<u8>>,
    published: Vec<(String, Vec<u8>)>,
}

impl RecordingRedis {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn published(&self) -> Vec<(String, Vec<u8>)> {
        self.inner
            .lock()
            .map(|state| state.published.clone())
            .unwrap_or_default()
    }

    pub fn get_raw(&self, key: &str) -> Option<Vec<u8>> {
        self.inner
            .lock()
            .ok()
            .and_then(|state| state.kv.get(key).cloned())
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, RecordingState>> {
        self.inner.lock().map_err(|_| ClusterError::Transport {
            reason: "recording redis lock poisoned".into(),
        })
    }
}

fn pattern_match(pattern: &str, key: &str) -> bool {
    if let Some(prefix) = pattern.strip_suffix('*') {
        key.starts_with(prefix)
    } else {
        pattern == key
    }
}

impl RedisTransport for RecordingRedis {
    fn publish(&self, channel: &str, payload: &[u8]) -> Result<()> {
        self.lock()?
            .published
            .push((channel.to_string(), payload.to_vec()));
        Ok(())
    }

    fn get(&self, key: &str) -> Result<Option<Vec<u8>>> {
        Ok(self.lock()?.kv.get(key).cloned())
    }

    fn set(&self, key: &str, value: &[u8]) -> Result<()> {
        self.lock()?.kv.insert(key.to_string(), value.to_vec());
        Ok(())
    }

    fn del(&self, key: &str) -> Result<()> {
        self.lock()?.kv.remove(key);
        Ok(())
    }

    fn keys(&self, pattern: &str) -> Result<Vec<String>> {
        let mut keys: Vec<_> = self
            .lock()?
            .kv
            .keys()
            .filter(|key| pattern_match(pattern, key))
            .cloned()
            .collect();
        keys.sort();
        Ok(keys)
    }

    fn cas(&self, key: &str, expected: Option<&[u8]>, next: &[u8]) -> Result<bool> {
        let mut state = self.lock()?;
        let matches = match (state.kv.get(key), expected) {
            (None, None) => true,
            (Some(current), Some(expected)) => current.as_slice() == expected,
            _ => false,
        };
        if !matches {
            return Ok(false);
        }
        state.kv.insert(key.to_string(), next.to_vec());
        Ok(true)
    }
}

/// Disconnected transport used when a process is configured for Redis but has
/// not opened a client yet. Every call fails closed.
#[derive(Clone, Debug)]
pub struct DisconnectedRedis {
    pub url: String,
}

impl RedisTransport for DisconnectedRedis {
    fn publish(&self, _channel: &str, _payload: &[u8]) -> Result<()> {
        Err(self.err())
    }
    fn get(&self, _key: &str) -> Result<Option<Vec<u8>>> {
        Err(self.err())
    }
    fn set(&self, _key: &str, _value: &[u8]) -> Result<()> {
        Err(self.err())
    }
    fn del(&self, _key: &str) -> Result<()> {
        Err(self.err())
    }
    fn keys(&self, _pattern: &str) -> Result<Vec<String>> {
        Err(self.err())
    }
    fn cas(&self, _key: &str, _expected: Option<&[u8]>, _next: &[u8]) -> Result<bool> {
        Err(self.err())
    }
}

impl DisconnectedRedis {
    fn err(&self) -> ClusterError {
        ClusterError::Transport {
            reason: format!("redis adapter is not connected ({})", self.url),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Epoch, Fence, LeasePhase};

    #[test]
    fn redis_adapter_writes_prefixed_lease_keys_with_cas() {
        let redis = RecordingRedis::new();
        let stores = RedisStores::new(redis.clone(), RedisConfig::default());
        let room = RoomId::new("WXYZ");
        let lease = RoomLease {
            room_id: room.clone(),
            owner: NodeId::new("n1"),
            fence: Fence(1),
            epoch: Epoch(1),
            expires_at_ms: 5_000,
            phase: LeasePhase::Active,
        };
        assert!(stores.cas(&room, None, lease.clone()).unwrap());
        assert_eq!(stores.get_lease(&room).unwrap(), Some(lease.clone()));
        assert!(redis.get_raw("coup:lease:WXYZ").is_some());

        let mut next = lease.clone();
        next.fence = Fence(2);
        assert!(!stores.cas(&room, None, next.clone()).unwrap());
        assert!(stores.cas(&room, Some(&lease), next.clone()).unwrap());
        assert_eq!(stores.get_lease(&room).unwrap().unwrap().fence, Fence(2));
    }

    #[test]
    fn redis_bus_publishes_to_prefixed_node_channel() {
        let redis = RecordingRedis::new();
        let bus = RedisBus::new(redis.clone(), RedisConfig::default());
        let inbox = bus
            .subscribe(&NodeId::new("n1"), Topic::Node(NodeId::new("n1")))
            .unwrap();
        bus.publish(BusMessage {
            id: crate::types::MessageId {
                node: NodeId::new("n2"),
                seq: 7,
            },
            from: NodeId::new("n2"),
            topic: Topic::Node(NodeId::new("n1")),
            kind: crate::bus::MessageKind::ClaimRequest {
                room: RoomId::new("ABCD"),
            },
            payload: b"{}".to_vec(),
        })
        .unwrap();
        assert_eq!(redis.published()[0].0, "coup:node:n1");
        assert_eq!(inbox.drain().unwrap().len(), 1);
    }

    #[test]
    fn disconnected_redis_fails_closed() {
        let stores = RedisStores::new(
            DisconnectedRedis {
                url: "redis://example".into(),
            },
            RedisConfig::default(),
        );
        let err = stores.get_lease(&RoomId::new("ABCD")).unwrap_err();
        match err {
            ClusterError::Transport { reason } => {
                assert!(reason.contains("not connected"));
            }
            other => panic!("unexpected error {other:?}"),
        }
    }
}
