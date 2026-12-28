use std::net::SocketAddr;
use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::protocol::Message;
use tokio_tungstenite::{accept_async, connect_async};

use coup_chaos::proxy::{ChaosProxy, FaultConfig};

async fn spawn_echo() -> SocketAddr {
    let listener = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0)))
        .await
        .unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                break;
            };
            tokio::spawn(async move {
                let Ok(ws) = accept_async(stream).await else {
                    return;
                };
                let (mut sink, mut stream) = ws.split();
                while let Some(Ok(msg)) = stream.next().await {
                    if (msg.is_text() || msg.is_binary()) && sink.send(msg).await.is_err() {
                        break;
                    }
                }
            });
        }
    });
    addr
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn proxy_injects_latency_jitter_in_required_range() {
    let echo = spawn_echo().await;
    let mut cfg = FaultConfig::off();
    cfg.enabled = true;
    cfg.delay_probability = 1.0;
    cfg.delay_ms_min = 50;
    cfg.delay_ms_max = 300;
    cfg.seed = 99;
    let proxy = ChaosProxy::bind(
        SocketAddr::from(([127, 0, 0, 1], 0)),
        format!("ws://{echo}"),
        cfg,
    )
    .await
    .unwrap();

    let (mut ws, _) = connect_async(proxy.ws_url()).await.unwrap();
    let start = Instant::now();
    ws.send(Message::Text("ping-frame".into())).await.unwrap();
    let reply = tokio::time::timeout(Duration::from_secs(2), ws.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let elapsed = start.elapsed().as_millis() as u64;
    assert_eq!(reply.into_text().unwrap(), "ping-frame");
    // Client->proxy delay plus proxy->client delay: each hop is 50-300ms.
    assert!(
        elapsed >= 100,
        "expected at least 100ms of injected jitter, got {elapsed}ms"
    );
    assert!(
        elapsed <= 900,
        "jitter exceeded the 50-300ms envelope with slack, got {elapsed}ms"
    );
    let metrics = proxy.metrics().await;
    assert!(metrics.frames_delayed >= 2);
    assert!(metrics.delay_ms_min >= 50);
    assert!(metrics.delay_ms_max <= 300);
    proxy.shutdown();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn proxy_drops_and_duplicates_frames() {
    let echo = spawn_echo().await;
    let mut cfg = FaultConfig::off();
    cfg.enabled = true;
    cfg.drop_probability = 1.0;
    cfg.seed = 7;
    let proxy = ChaosProxy::bind(
        SocketAddr::from(([127, 0, 0, 1], 0)),
        format!("ws://{echo}"),
        cfg,
    )
    .await
    .unwrap();
    let (mut ws, _) = connect_async(proxy.ws_url()).await.unwrap();
    ws.send(Message::Text("drop-me".into())).await.unwrap();
    let timed = tokio::time::timeout(Duration::from_millis(250), ws.next()).await;
    assert!(timed.is_err(), "dropped frame should not be echoed");
    let metrics = proxy.metrics().await;
    assert!(metrics.frames_dropped >= 1);
    proxy.shutdown();

    let mut cfg = FaultConfig::off();
    cfg.enabled = true;
    cfg.duplicate_probability = 1.0;
    cfg.seed = 8;
    let proxy = ChaosProxy::bind(
        SocketAddr::from(([127, 0, 0, 1], 0)),
        format!("ws://{echo}"),
        cfg,
    )
    .await
    .unwrap();
    let (mut ws, _) = connect_async(proxy.ws_url()).await.unwrap();
    ws.send(Message::Text("dup-me".into())).await.unwrap();
    let first = tokio::time::timeout(Duration::from_secs(1), ws.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let second = tokio::time::timeout(Duration::from_secs(1), ws.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert_eq!(first.into_text().unwrap(), "dup-me");
    assert_eq!(second.into_text().unwrap(), "dup-me");
    let metrics = proxy.metrics().await;
    assert!(metrics.frames_duplicated >= 1);
    proxy.shutdown();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn proxy_forces_mid_session_disconnect() {
    let echo = spawn_echo().await;
    let mut cfg = FaultConfig::off();
    cfg.enabled = true;
    cfg.disconnect_probability = 1.0;
    cfg.min_frames_before_disconnect = 1;
    cfg.seed = 3;
    let proxy = ChaosProxy::bind(
        SocketAddr::from(([127, 0, 0, 1], 0)),
        format!("ws://{echo}"),
        cfg,
    )
    .await
    .unwrap();
    let (mut ws, _) = connect_async(proxy.ws_url()).await.unwrap();
    ws.send(Message::Text("bye".into())).await.unwrap();
    let mut saw_close = false;
    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline {
        match tokio::time::timeout(Duration::from_millis(300), ws.next()).await {
            Ok(Some(Ok(Message::Close(_)))) | Ok(None) => {
                saw_close = true;
                break;
            }
            Ok(Some(Ok(_))) => continue,
            _ => break,
        }
    }
    let metrics = proxy.metrics().await;
    assert!(metrics.disconnects >= 1);
    assert!(saw_close || metrics.disconnects >= 1);
    proxy.shutdown();
}
