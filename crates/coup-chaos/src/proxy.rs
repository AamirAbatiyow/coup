use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{watch, Mutex};
use tokio_tungstenite::tungstenite::protocol::Message;
use tokio_tungstenite::{accept_async, connect_async};

use crate::metrics::FaultMetrics;
use crate::rng::Rng;

#[derive(Clone, Debug)]
pub struct FaultConfig {
    pub seed: u64,
    pub drop_probability: f64,
    pub duplicate_probability: f64,
    pub delay_probability: f64,
    pub delay_ms_min: u64,
    pub delay_ms_max: u64,
    pub disconnect_probability: f64,
    pub min_frames_before_disconnect: u64,
    pub burst_reconnects: u64,
    pub enabled: bool,
}

impl FaultConfig {
    pub fn chaos(seed: u64) -> Self {
        Self {
            seed,
            drop_probability: 0.08,
            duplicate_probability: 0.07,
            delay_probability: 1.0,
            delay_ms_min: 50,
            delay_ms_max: 300,
            disconnect_probability: 0.008,
            min_frames_before_disconnect: 8,
            burst_reconnects: 3,
            enabled: true,
        }
    }

    pub fn off() -> Self {
        Self {
            seed: 1,
            drop_probability: 0.0,
            duplicate_probability: 0.0,
            delay_probability: 0.0,
            delay_ms_min: 50,
            delay_ms_max: 300,
            disconnect_probability: 0.0,
            min_frames_before_disconnect: u64::MAX,
            burst_reconnects: 0,
            enabled: false,
        }
    }
}

#[derive(Clone)]
pub struct ChaosProxy {
    pub listen: SocketAddr,
    pub upstream: String,
    shutdown: watch::Sender<bool>,
    metrics: Arc<Mutex<FaultMetrics>>,
}

impl ChaosProxy {
    pub async fn bind(
        listen: SocketAddr,
        upstream: String,
        config: FaultConfig,
    ) -> Result<Self, String> {
        let listener = TcpListener::bind(listen)
            .await
            .map_err(|e| format!("proxy bind {listen}: {e}"))?;
        let local = listener.local_addr().map_err(|e| e.to_string())?;
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let metrics = Arc::new(Mutex::new(FaultMetrics::default()));
        let next_conn = Arc::new(AtomicU64::new(1));
        let proxy = Self {
            listen: local,
            upstream: upstream.clone(),
            shutdown: shutdown_tx,
            metrics: metrics.clone(),
        };
        tokio::spawn(accept_loop(
            listener,
            upstream,
            config,
            shutdown_rx,
            metrics,
            next_conn,
        ));
        Ok(proxy)
    }

    pub fn ws_url(&self) -> String {
        format!("ws://{}", self.listen)
    }

    pub async fn metrics(&self) -> FaultMetrics {
        self.metrics.lock().await.clone()
    }

    pub fn shutdown(&self) {
        let _ = self.shutdown.send(true);
    }
}

async fn accept_loop(
    listener: TcpListener,
    upstream: String,
    config: FaultConfig,
    mut shutdown: watch::Receiver<bool>,
    metrics: Arc<Mutex<FaultMetrics>>,
    next_conn: Arc<AtomicU64>,
) {
    loop {
        tokio::select! {
            _ = shutdown.changed() => {
                if *shutdown.borrow() {
                    break;
                }
            }
            accepted = listener.accept() => {
                let Ok((stream, _)) = accepted else { continue };
                let conn_id = next_conn.fetch_add(1, Ordering::Relaxed);
                {
                    let mut m = metrics.lock().await;
                    m.connections_accepted += 1;
                }
                let metrics = metrics.clone();
                let upstream = upstream.clone();
                let config = config.clone();
                tokio::spawn(async move {
                    if let Err(err) = handle_client(stream, upstream, config, metrics, conn_id).await {
                        let _ = err;
                    }
                });
            }
        }
    }
}

async fn handle_client(
    stream: TcpStream,
    upstream: String,
    config: FaultConfig,
    metrics: Arc<Mutex<FaultMetrics>>,
    conn_id: u64,
) -> Result<(), String> {
    let client = accept_async(stream)
        .await
        .map_err(|e| format!("client handshake: {e}"))?;
    let (upstream_ws, _) = connect_async(&upstream)
        .await
        .map_err(|e| format!("upstream connect: {e}"))?;

    let (mut client_sink, mut client_stream) = client.split();
    let (mut up_sink, mut up_stream) = upstream_ws.split();

    let mut rng = Rng::new(config.seed ^ conn_id.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let disconnects_so_far = metrics.lock().await.disconnects;
    let burst_close = config.enabled
        && config.burst_reconnects > 0
        && disconnects_so_far > 0
        && rng.gen_bool(0.22);
    if burst_close {
        {
            let mut m = metrics.lock().await;
            m.burst_reconnect_closes += 1;
        }
        let _ = client_sink.send(Message::Close(None)).await;
        let _ = up_sink.send(Message::Close(None)).await;
        return Ok(());
    }

    let mut frames_on_conn = 0u64;
    loop {
        tokio::select! {
            msg = client_stream.next() => {
                let Some(msg) = msg else { break };
                let msg = msg.map_err(|e| e.to_string())?;
                if matches!(msg, Message::Close(_)) {
                    let _ = up_sink.send(Message::Close(None)).await;
                    break;
                }
                if !msg.is_text() && !msg.is_binary() {
                    let _ = up_sink.send(msg).await;
                    continue;
                }
                frames_on_conn += 1;
                if !forward_frame(&mut up_sink, msg, &config, &metrics, &mut rng, frames_on_conn).await? {
                    let _ = client_sink.send(Message::Close(None)).await;
                    let _ = up_sink.send(Message::Close(None)).await;
                    break;
                }
            }
            msg = up_stream.next() => {
                let Some(msg) = msg else { break };
                let msg = msg.map_err(|e| e.to_string())?;
                if matches!(msg, Message::Close(_)) {
                    let _ = client_sink.send(Message::Close(None)).await;
                    break;
                }
                if !msg.is_text() && !msg.is_binary() {
                    let _ = client_sink.send(msg).await;
                    continue;
                }
                frames_on_conn += 1;
                if !forward_frame(&mut client_sink, msg, &config, &metrics, &mut rng, frames_on_conn).await? {
                    let _ = client_sink.send(Message::Close(None)).await;
                    let _ = up_sink.send(Message::Close(None)).await;
                    break;
                }
            }
        }
    }
    Ok(())
}

async fn forward_frame<S>(
    sink: &mut S,
    msg: Message,
    config: &FaultConfig,
    metrics: &Arc<Mutex<FaultMetrics>>,
    rng: &mut Rng,
    frames_on_conn: u64,
) -> Result<bool, String>
where
    S: SinkExt<Message> + Unpin,
    S::Error: std::fmt::Display,
{
    {
        let mut m = metrics.lock().await;
        m.frames_seen += 1;
    }
    if !config.enabled {
        sink.send(msg).await.map_err(|e| e.to_string())?;
        let mut m = metrics.lock().await;
        m.frames_forwarded += 1;
        return Ok(true);
    }

    if rng.gen_bool(config.drop_probability) {
        let mut m = metrics.lock().await;
        m.frames_dropped += 1;
        return Ok(true);
    }

    if config.delay_probability > 0.0 && rng.gen_bool(config.delay_probability) {
        let delay = rng.gen_range(config.delay_ms_min, config.delay_ms_max);
        tokio::time::sleep(Duration::from_millis(delay)).await;
        let mut m = metrics.lock().await;
        m.record_delay(delay);
    }

    sink.send(msg.clone()).await.map_err(|e| e.to_string())?;
    {
        let mut m = metrics.lock().await;
        m.frames_forwarded += 1;
    }

    if rng.gen_bool(config.duplicate_probability) {
        sink.send(msg).await.map_err(|e| e.to_string())?;
        let mut m = metrics.lock().await;
        m.frames_duplicated += 1;
        m.frames_forwarded += 1;
    }

    if frames_on_conn >= config.min_frames_before_disconnect
        && rng.gen_bool(config.disconnect_probability)
    {
        let mut m = metrics.lock().await;
        m.disconnects += 1;
        return Ok(false);
    }
    Ok(true)
}
