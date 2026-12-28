use crate::error::{ClusterError, Result};
use crate::types::{Fence, MessageId, NodeId, RoomId, RoomSnapshot};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Topic {
    Node(NodeId),
    Room(RoomId),
    Broadcast,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MessageKind {
    Command {
        room: RoomId,
        command_id: u64,
        fence: Option<Fence>,
    },
    CommandAck {
        room: RoomId,
        command_id: u64,
        fence: Fence,
        log_len: usize,
        duplicate: bool,
    },
    CommandNack {
        room: RoomId,
        command_id: u64,
        reason: String,
    },
    ClaimRequest {
        room: RoomId,
    },
    HandoffOffer {
        snapshot: RoomSnapshot,
        to: NodeId,
    },
    HandoffAccept {
        room: RoomId,
        fence: Fence,
    },
    HandoffComplete {
        room: RoomId,
        fence: Fence,
        owner: NodeId,
    },
    RoomEvent {
        room: RoomId,
        fence: Fence,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BusMessage {
    pub id: MessageId,
    pub from: NodeId,
    pub topic: Topic,
    pub kind: MessageKind,
    pub payload: Vec<u8>,
}

/// Cross-node forwarding. Implementations must be safe to share across nodes.
pub trait ClusterBus: Send + Sync {
    fn publish(&self, message: BusMessage) -> Result<()>;
    fn subscribe(&self, subscriber: &NodeId, topic: Topic) -> Result<BusInbox>;
}

/// Drainable inbox for one subscription.
#[derive(Clone, Default)]
pub struct BusInbox {
    queue: Arc<Mutex<VecDeque<BusMessage>>>,
}

impl BusInbox {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&self, message: BusMessage) -> Result<()> {
        self.queue
            .lock()
            .map_err(|_| ClusterError::Transport {
                reason: "inbox lock poisoned".into(),
            })?
            .push_back(message);
        Ok(())
    }

    pub fn drain(&self) -> Result<Vec<BusMessage>> {
        let mut queue = self.queue.lock().map_err(|_| ClusterError::Transport {
            reason: "inbox lock poisoned".into(),
        })?;
        Ok(queue.drain(..).collect())
    }

    pub fn len(&self) -> usize {
        self.queue.lock().map(|q| q.len()).unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[derive(Default)]
struct MemoryBusState {
    subscribers: HashMap<Topic, Vec<(NodeId, BusInbox)>>,
    published: Vec<BusMessage>,
}

/// In-memory multi-node pub/sub fabric.
#[derive(Clone, Default)]
pub struct MemoryBus {
    inner: Arc<Mutex<MemoryBusState>>,
}

impl MemoryBus {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn published(&self) -> Result<Vec<BusMessage>> {
        Ok(self
            .inner
            .lock()
            .map_err(|_| ClusterError::Transport {
                reason: "memory bus lock poisoned".into(),
            })?
            .published
            .clone())
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, MemoryBusState>> {
        self.inner.lock().map_err(|_| ClusterError::Transport {
            reason: "memory bus lock poisoned".into(),
        })
    }
}

impl ClusterBus for MemoryBus {
    fn publish(&self, message: BusMessage) -> Result<()> {
        let mut state = self.lock()?;
        if let Some(subs) = state.subscribers.get(&message.topic) {
            for (_, inbox) in subs {
                inbox.push(message.clone())?;
            }
        }
        if message.topic != Topic::Broadcast {
            if let Some(subs) = state.subscribers.get(&Topic::Broadcast) {
                for (_, inbox) in subs {
                    inbox.push(message.clone())?;
                }
            }
        }
        state.published.push(message);
        Ok(())
    }

    fn subscribe(&self, subscriber: &NodeId, topic: Topic) -> Result<BusInbox> {
        let inbox = BusInbox::new();
        self.lock()?
            .subscribers
            .entry(topic)
            .or_default()
            .push((subscriber.clone(), inbox.clone()));
        Ok(inbox)
    }
}

/// Bus view that refuses publish/subscribe while the node is isolated.
#[derive(Clone)]
pub struct PartitionedBus<B> {
    inner: B,
    node: NodeId,
    isolated: Arc<dyn Fn() -> bool + Send + Sync>,
}

impl<B> PartitionedBus<B> {
    pub fn new(inner: B, node: NodeId, isolated: Arc<dyn Fn() -> bool + Send + Sync>) -> Self {
        Self {
            inner,
            node,
            isolated,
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

impl<B: ClusterBus> ClusterBus for PartitionedBus<B> {
    fn publish(&self, message: BusMessage) -> Result<()> {
        self.check()?;
        self.inner.publish(message)
    }

    fn subscribe(&self, subscriber: &NodeId, topic: Topic) -> Result<BusInbox> {
        self.check()?;
        self.inner.subscribe(subscriber, topic)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_bus_delivers_to_topic_subscribers() {
        let bus = MemoryBus::new();
        let inbox = bus
            .subscribe(&NodeId::new("n1"), Topic::Node(NodeId::new("n1")))
            .unwrap();
        bus.publish(BusMessage {
            id: MessageId {
                node: NodeId::new("n2"),
                seq: 1,
            },
            from: NodeId::new("n2"),
            topic: Topic::Node(NodeId::new("n1")),
            kind: MessageKind::ClaimRequest {
                room: RoomId::new("ABCD"),
            },
            payload: Vec::new(),
        })
        .unwrap();
        let drained = inbox.drain().unwrap();
        assert_eq!(drained.len(), 1);
        assert_eq!(drained[0].from, NodeId::new("n2"));
    }
}
