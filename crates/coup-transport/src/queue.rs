use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use bytes::Bytes;
use tokio::sync::Notify;

use crate::config::OverflowPolicy;
use crate::error::SendError;
use crate::ids::ClientId;

pub(crate) struct OutboundQueue {
    client: ClientId,
    capacity: usize,
    policy: OverflowPolicy,
    inner: Mutex<VecDeque<Bytes>>,
    notify: Notify,
    closed: AtomicBool,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub(crate) enum PushResult {
    Queued,
    DroppedOldest,
    Full,
}

impl OutboundQueue {
    pub(crate) fn new(client: ClientId, capacity: usize, policy: OverflowPolicy) -> Self {
        Self {
            client,
            capacity,
            policy,
            inner: Mutex::new(VecDeque::with_capacity(capacity)),
            notify: Notify::new(),
            closed: AtomicBool::new(false),
        }
    }

    pub(crate) fn try_push(&self, payload: Bytes) -> Result<PushResult, SendError> {
        if self.closed.load(Ordering::Acquire) {
            return Err(SendError::Closed(self.client));
        }
        let mut buf = self.inner.lock().expect("outbound queue");
        if buf.len() >= self.capacity {
            match self.policy {
                OverflowPolicy::DropOldest => {
                    buf.pop_front();
                    buf.push_back(payload);
                    drop(buf);
                    self.notify.notify_one();
                    return Ok(PushResult::DroppedOldest);
                }
                OverflowPolicy::Reject | OverflowPolicy::Disconnect => {
                    return Ok(PushResult::Full);
                }
            }
        }
        buf.push_back(payload);
        drop(buf);
        self.notify.notify_one();
        Ok(PushResult::Queued)
    }

    pub(crate) async fn pop(&self) -> Option<Bytes> {
        loop {
            if let Some(item) = self.try_pop() {
                return Some(item);
            }
            if self.closed.load(Ordering::Acquire) {
                return self.try_pop();
            }
            let notified = self.notify.notified();
            if let Some(item) = self.try_pop() {
                return Some(item);
            }
            if self.closed.load(Ordering::Acquire) {
                return self.try_pop();
            }
            notified.await;
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.inner.lock().expect("outbound queue").len()
    }

    pub(crate) fn close(&self) {
        self.closed.store(true, Ordering::Release);
        self.notify.notify_waiters();
    }

    fn try_pop(&self) -> Option<Bytes> {
        self.inner.lock().expect("outbound queue").pop_front()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reject_policy_reports_full_without_growing() {
        let queue = OutboundQueue::new(ClientId::new(1), 2, OverflowPolicy::Reject);
        assert_eq!(
            queue.try_push(Bytes::from_static(b"a")).unwrap(),
            PushResult::Queued
        );
        assert_eq!(
            queue.try_push(Bytes::from_static(b"b")).unwrap(),
            PushResult::Queued
        );
        assert_eq!(
            queue.try_push(Bytes::from_static(b"c")).unwrap(),
            PushResult::Full
        );
        assert_eq!(queue.len(), 2);
    }

    #[test]
    fn drop_oldest_keeps_capacity_and_latest_payload() {
        let queue = OutboundQueue::new(ClientId::new(1), 2, OverflowPolicy::DropOldest);
        queue.try_push(Bytes::from_static(b"a")).unwrap();
        queue.try_push(Bytes::from_static(b"b")).unwrap();
        assert_eq!(
            queue.try_push(Bytes::from_static(b"c")).unwrap(),
            PushResult::DroppedOldest
        );
        assert_eq!(queue.try_pop().as_deref(), Some(&b"b"[..]));
        assert_eq!(queue.try_pop().as_deref(), Some(&b"c"[..]));
    }
}
