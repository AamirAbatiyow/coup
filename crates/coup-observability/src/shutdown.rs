use crate::health::Health;
use crate::metrics::Metrics;
use crate::rooms::RoomRegistry;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;
use tracing::{info, warn};

#[derive(Clone)]
pub struct Drain {
    health: Health,
    rooms: RoomRegistry,
    metrics: Metrics,
    timeout: Duration,
    started: Arc<AtomicBool>,
    tx: watch::Sender<bool>,
    rx: watch::Receiver<bool>,
}

impl Drain {
    pub fn new(health: Health, rooms: RoomRegistry, metrics: Metrics, timeout: Duration) -> Self {
        let (tx, rx) = watch::channel(false);
        Self {
            health,
            rooms,
            metrics,
            timeout,
            started: Arc::new(AtomicBool::new(false)),
            tx,
            rx,
        }
    }

    pub fn subscribe(&self) -> watch::Receiver<bool> {
        self.rx.clone()
    }

    pub fn is_draining(&self) -> bool {
        *self.rx.borrow()
    }

    /// Begin drain once. Later calls reuse the same in-flight drain.
    pub async fn begin(&self) {
        if self
            .started
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            info!("drain already in progress");
            return;
        }

        info!("SIGTERM received; marking unready and draining rooms");
        self.health.set_draining(true);
        self.rooms.set_draining(true);
        let _ = self.tx.send(true);

        if let Err(err) = self.rooms.persist_all() {
            self.metrics.inc_error("drain");
            warn!(error = %err, "failed to persist rooms during drain");
        }
        if let Err(err) = self.rooms.flush() {
            self.metrics.inc_error("drain");
            warn!(error = %err, "failed to flush snapshot store during drain");
        }

        let deadline = tokio::time::Instant::now() + self.timeout;
        loop {
            let connected = self.rooms.connected_players();
            if connected == 0 {
                info!("all player sockets closed");
                break;
            }
            if tokio::time::Instant::now() >= deadline {
                warn!(connected, "drain timeout reached with sockets still open");
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }
}

pub async fn wait_for_shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("install SIGTERM handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}
