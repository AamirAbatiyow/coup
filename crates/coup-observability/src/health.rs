use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[derive(Clone, Default)]
pub struct Health {
    ready: Arc<AtomicBool>,
    draining: Arc<AtomicBool>,
}

#[derive(Debug, Serialize)]
pub struct HealthBody {
    pub status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<&'static str>,
}

impl Health {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_ready(&self, ready: bool) {
        self.ready.store(ready, Ordering::SeqCst);
    }

    pub fn set_draining(&self, draining: bool) {
        self.draining.store(draining, Ordering::SeqCst);
        if draining {
            self.set_ready(false);
        }
    }

    pub fn is_ready(&self) -> bool {
        self.ready.load(Ordering::SeqCst) && !self.is_draining()
    }

    pub fn is_draining(&self) -> bool {
        self.draining.load(Ordering::SeqCst)
    }

    pub fn live_body(&self) -> HealthBody {
        HealthBody {
            status: "ok",
            reason: None,
        }
    }

    pub fn ready_body(&self, store_ok: bool) -> (bool, HealthBody) {
        if self.is_draining() {
            return (
                false,
                HealthBody {
                    status: "not_ready",
                    reason: Some("draining"),
                },
            );
        }
        if !store_ok {
            return (
                false,
                HealthBody {
                    status: "not_ready",
                    reason: Some("snapshot_store"),
                },
            );
        }
        if !self.ready.load(Ordering::SeqCst) {
            return (
                false,
                HealthBody {
                    status: "not_ready",
                    reason: Some("starting"),
                },
            );
        }
        (
            true,
            HealthBody {
                status: "ready",
                reason: None,
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drain_clears_readiness() {
        let health = Health::new();
        health.set_ready(true);
        assert!(health.is_ready());
        health.set_draining(true);
        assert!(!health.is_ready());
        let (ok, body) = health.ready_body(true);
        assert!(!ok);
        assert_eq!(body.reason, Some("draining"));
    }
}
