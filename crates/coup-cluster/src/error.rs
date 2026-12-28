use crate::types::{Fence, NodeId, RoomId};
use std::fmt;

/// Cluster routing, lease, and transport errors.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClusterError {
    NoLiveNodes,
    SplitBrain {
        live: usize,
        voters: usize,
    },
    Partitioned {
        node: NodeId,
    },
    NotOwner {
        room: RoomId,
        owner: Option<NodeId>,
    },
    StaleFence {
        room: RoomId,
        presented: Fence,
        current: Fence,
    },
    Migrating {
        room: RoomId,
        from: NodeId,
        to: NodeId,
    },
    UnknownRoom {
        room: RoomId,
    },
    UnknownNode {
        node: NodeId,
    },
    Retry {
        reason: String,
    },
    Transport {
        reason: String,
    },
    Codec {
        reason: String,
    },
    CasConflict {
        room: RoomId,
    },
}

impl fmt::Display for ClusterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoLiveNodes => write!(f, "no live cluster nodes"),
            Self::SplitBrain { live, voters } => {
                write!(
                    f,
                    "split-brain fence: {live} live members, need majority of {voters}"
                )
            }
            Self::Partitioned { node } => write!(f, "node {node} is partitioned from the fabric"),
            Self::NotOwner { room, owner } => match owner {
                Some(owner) => write!(f, "room {room} is owned by {owner}"),
                None => write!(f, "room {room} has no owner"),
            },
            Self::StaleFence {
                room,
                presented,
                current,
            } => write!(
                f,
                "stale fence for room {room}: presented {}, current {}",
                presented.0, current.0
            ),
            Self::Migrating { room, from, to } => {
                write!(f, "room {room} is migrating from {from} to {to}")
            }
            Self::UnknownRoom { room } => write!(f, "unknown room {room}"),
            Self::UnknownNode { node } => write!(f, "unknown node {node}"),
            Self::Retry { reason } => write!(f, "retry: {reason}"),
            Self::Transport { reason } => write!(f, "transport: {reason}"),
            Self::Codec { reason } => write!(f, "codec: {reason}"),
            Self::CasConflict { room } => write!(f, "lease cas conflict for room {room}"),
        }
    }
}

impl std::error::Error for ClusterError {}

pub type Result<T> = std::result::Result<T, ClusterError>;
