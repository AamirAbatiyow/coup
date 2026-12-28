use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use bytes::Bytes;
use tokio::net::TcpListener;
use tokio::sync::{mpsc, Notify};
use tokio::task::JoinHandle;
use tokio::time::Instant;

use crate::config::{OverflowPolicy, TransportConfig};
use crate::error::{SendError, TransportError};
use crate::ids::{ClientId, SessionToken};
use crate::queue::{OutboundQueue, PushResult};
use crate::session::{LeaveReason, SessionPhase};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InboundEvent {
    Joined {
        client: ClientId,
        resumed: bool,
    },
    Payload {
        client: ClientId,
        bytes: Bytes,
    },
    Left {
        client: ClientId,
        reason: LeaveReason,
    },
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct BroadcastReport {
    pub delivered: Vec<ClientId>,
    pub rejected: Vec<(ClientId, SendError)>,
}

#[derive(Debug)]
pub(crate) enum Control {
    Welcome(String),
    Ping([u8; 8]),
    Pong(Bytes),
    Close,
}

pub(crate) struct LiveConn {
    pub generation: u64,
    pub control: mpsc::UnboundedSender<Control>,
}

pub(crate) struct Slot {
    pub id: ClientId,
    pub token: SessionToken,
    pub queue: Arc<OutboundQueue>,
    pub live: Option<LiveConn>,
    pub phase: SessionPhase,
    pub generation: u64,
}

pub(crate) struct Inner {
    pub config: TransportConfig,
    clients: Mutex<HashMap<ClientId, Slot>>,
    tokens: Mutex<HashMap<SessionToken, ClientId>>,
    next_id: AtomicU64,
    events: mpsc::UnboundedSender<InboundEvent>,
    shutdown: Notify,
}

#[derive(Clone)]
pub struct Transport {
    pub(crate) inner: Arc<Inner>,
    local_addr: SocketAddr,
}

pub struct EventStream {
    rx: mpsc::UnboundedReceiver<InboundEvent>,
}

impl EventStream {
    pub async fn recv(&mut self) -> Option<InboundEvent> {
        self.rx.recv().await
    }
}

pub struct BoundTransport {
    pub transport: Transport,
    pub events: EventStream,
    accept_task: JoinHandle<()>,
}

impl BoundTransport {
    pub fn local_addr(&self) -> SocketAddr {
        self.transport.local_addr
    }

    pub async fn shutdown(self) {
        self.transport.inner.shutdown.notify_waiters();
        self.accept_task.abort();
        let ids: Vec<ClientId> = self
            .transport
            .inner
            .clients
            .lock()
            .expect("clients")
            .keys()
            .copied()
            .collect();
        for id in ids {
            self.transport
                .inner
                .close_client(id, LeaveReason::PeerClosed);
        }
    }
}

impl Transport {
    pub async fn bind(config: TransportConfig) -> Result<BoundTransport, TransportError> {
        config.validate()?;
        let listener = TcpListener::bind(config.bind).await?;
        let local_addr = listener.local_addr()?;
        let (events_tx, events_rx) = mpsc::unbounded_channel();
        let inner = Arc::new(Inner {
            config,
            clients: Mutex::new(HashMap::new()),
            tokens: Mutex::new(HashMap::new()),
            next_id: AtomicU64::new(1),
            events: events_tx,
            shutdown: Notify::new(),
        });
        let accept_inner = inner.clone();
        let accept_task = tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = accept_inner.shutdown.notified() => break,
                    accepted = listener.accept() => {
                        match accepted {
                            Ok((stream, _)) => {
                                let conn_inner = accept_inner.clone();
                                tokio::spawn(async move {
                                    crate::conn::serve_tcp(conn_inner, stream).await;
                                });
                            }
                            Err(_) => break,
                        }
                    }
                }
            }
        });
        Ok(BoundTransport {
            transport: Transport { inner, local_addr },
            events: EventStream { rx: events_rx },
            accept_task,
        })
    }

    pub fn try_send(&self, client: ClientId, payload: impl Into<Bytes>) -> Result<(), SendError> {
        let payload = payload.into();
        if payload.len() > self.inner.config.max_payload_bytes {
            return Err(SendError::PayloadTooLarge);
        }
        self.inner.try_send(client, payload)
    }

    pub fn try_broadcast(&self, payload: impl Into<Bytes>) -> BroadcastReport {
        let payload = payload.into();
        let ids: Vec<ClientId> = self
            .inner
            .clients
            .lock()
            .expect("clients")
            .keys()
            .copied()
            .collect();
        let mut report = BroadcastReport::default();
        for id in ids {
            match self.try_send(id, payload.clone()) {
                Ok(()) => report.delivered.push(id),
                Err(err) => report.rejected.push((id, err)),
            }
        }
        report
    }

    pub fn queue_len(&self, client: ClientId) -> Option<usize> {
        self.inner
            .clients
            .lock()
            .expect("clients")
            .get(&client)
            .map(|slot| slot.queue.len())
    }

    pub fn client_ids(&self) -> Vec<ClientId> {
        self.inner
            .clients
            .lock()
            .expect("clients")
            .keys()
            .copied()
            .collect()
    }
}

impl Inner {
    pub(crate) fn alloc_id(&self) -> ClientId {
        ClientId::new(self.next_id.fetch_add(1, Ordering::Relaxed))
    }

    pub(crate) fn emit(&self, event: InboundEvent) {
        let _ = self.events.send(event);
    }

    pub(crate) fn lookup_token(&self, token: &SessionToken) -> Option<ClientId> {
        self.tokens.lock().expect("tokens").get(token).copied()
    }

    pub(crate) fn attach(
        &self,
        presented: Option<SessionToken>,
        control: mpsc::UnboundedSender<Control>,
    ) -> (ClientId, SessionToken, u64, Arc<OutboundQueue>, bool) {
        let now = Instant::now();
        if let Some(token) = presented {
            if let Some(client) = self.lookup_token(&token) {
                let mut clients = self.clients.lock().expect("clients");
                if let Some(slot) = clients.get_mut(&client) {
                    if slot.token.ct_eq(&token) {
                        if let Some(live) = slot.live.take() {
                            let _ = live.control.send(Control::Close);
                        }
                        slot.generation = slot.generation.wrapping_add(1);
                        slot.phase.on_resume(now);
                        slot.live = Some(LiveConn {
                            generation: slot.generation,
                            control,
                        });
                        return (
                            slot.id,
                            slot.token,
                            slot.generation,
                            slot.queue.clone(),
                            true,
                        );
                    }
                }
            }
        }

        let id = self.alloc_id();
        let token = SessionToken::generate();
        let queue = Arc::new(OutboundQueue::new(
            id,
            self.config.send_queue_capacity,
            self.config.overflow,
        ));
        let generation = 1;
        let slot = Slot {
            id,
            token,
            queue: queue.clone(),
            live: Some(LiveConn {
                generation,
                control,
            }),
            phase: SessionPhase::live(now),
            generation,
        };
        self.clients.lock().expect("clients").insert(id, slot);
        self.tokens.lock().expect("tokens").insert(token, id);
        (id, token, generation, queue, false)
    }

    pub(crate) fn try_send(&self, client: ClientId, payload: Bytes) -> Result<(), SendError> {
        let queue = {
            let clients = self.clients.lock().expect("clients");
            let slot = clients
                .get(&client)
                .ok_or(SendError::UnknownClient(client))?;
            slot.queue.clone()
        };
        match queue.try_push(payload)? {
            PushResult::Queued | PushResult::DroppedOldest => Ok(()),
            PushResult::Full => {
                if self.config.overflow == OverflowPolicy::Disconnect {
                    self.close_client(client, LeaveReason::SlowConsumer);
                }
                Err(SendError::QueueFull(client))
            }
        }
    }

    pub(crate) fn mark_live_activity(&self, client: ClientId, generation: u64) {
        let mut clients = self.clients.lock().expect("clients");
        if let Some(slot) = clients.get_mut(&client) {
            if slot.generation == generation {
                slot.phase.on_resume(Instant::now());
            }
        }
    }

    pub(crate) fn on_pong(&self, client: ClientId, generation: u64, nonce: u64) {
        let mut clients = self.clients.lock().expect("clients");
        if let Some(slot) = clients.get_mut(&client) {
            if slot.generation == generation {
                slot.phase.on_pong(nonce, Instant::now());
            }
        }
    }

    pub(crate) fn tick_live(
        &self,
        client: ClientId,
        generation: u64,
    ) -> crate::session::SessionTick {
        let mut clients = self.clients.lock().expect("clients");
        let Some(slot) = clients.get_mut(&client) else {
            return crate::session::SessionTick::Close {
                reason: LeaveReason::PeerClosed,
            };
        };
        if slot.generation != generation {
            return crate::session::SessionTick::Close {
                reason: LeaveReason::Replaced,
            };
        }
        let tick = slot.phase.tick(Instant::now(), &self.config);
        if matches!(tick, crate::session::SessionTick::SendPing { .. }) {
            slot.phase.bump_nonce();
        }
        tick
    }

    pub(crate) fn socket_closed(self: &Arc<Self>, client: ClientId, generation: u64) {
        {
            let mut clients = self.clients.lock().expect("clients");
            let Some(slot) = clients.get_mut(&client) else {
                return;
            };
            if slot.generation != generation {
                return;
            }
            if slot.live.as_ref().map(|live| live.generation) == Some(generation) {
                slot.live = None;
            }
            slot.phase.on_socket_drop(Instant::now());
        }
        let inner = self.clone();
        let grace = self.config.disconnect_grace;
        tokio::spawn(async move {
            tokio::time::sleep(grace).await;
            inner.expire_grace(client, generation);
        });
    }

    pub(crate) fn expire_grace(&self, client: ClientId, generation: u64) {
        let should_close = {
            let clients = self.clients.lock().expect("clients");
            matches!(
                clients.get(&client),
                Some(slot) if slot.generation == generation && slot.live.is_none()
            )
        };
        if should_close {
            self.close_client(client, LeaveReason::GraceExpired);
        }
    }

    pub(crate) fn close_client(&self, client: ClientId, reason: LeaveReason) {
        let removed = {
            let mut clients = self.clients.lock().expect("clients");
            clients.remove(&client)
        };
        let Some(slot) = removed else {
            return;
        };
        self.tokens.lock().expect("tokens").remove(&slot.token);
        slot.queue.close();
        if let Some(live) = slot.live {
            let _ = live.control.send(Control::Close);
        }
        self.emit(InboundEvent::Left { client, reason });
    }

    pub(crate) fn generation_matches(&self, client: ClientId, generation: u64) -> bool {
        self.clients
            .lock()
            .expect("clients")
            .get(&client)
            .map(|slot| slot.generation == generation)
            .unwrap_or(false)
    }
}
