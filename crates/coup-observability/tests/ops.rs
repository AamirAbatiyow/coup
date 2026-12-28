use coup_observability::app::{build_state, serve_with_listener};
use coup_observability::config::Config;
use coup_observability::logging::init_tracing;
use futures_util::{SinkExt, StreamExt};
use std::net::SocketAddr;
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::sync::oneshot;
use tokio_tungstenite::tungstenite::Message;

async fn spawn_server(snapshot_path: std::path::PathBuf) -> (SocketAddr, oneshot::Sender<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let config = Config::for_test(addr, snapshot_path);
    init_tracing(&config);
    let state = build_state(&config).unwrap();
    let drain = state.drain.clone();
    let rooms = state.rooms.clone();
    let (tx, rx) = oneshot::channel::<()>();
    tokio::spawn(async move {
        serve_with_listener(listener, state, async move {
            let _ = rx.await;
            drain.begin().await;
        })
        .await
        .unwrap();
        rooms.persist_all().unwrap();
        rooms.flush().unwrap();
    });
    wait_ready(addr).await;
    (addr, tx)
}

async fn wait_ready(addr: SocketAddr) {
    for _ in 0..50 {
        if let Ok(resp) = req_get(addr, "/readyz").await {
            if resp.starts_with("HTTP/1.1 200") {
                return;
            }
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("server did not become ready");
}

async fn req_get(addr: SocketAddr, path: &str) -> std::io::Result<String> {
    http(addr, "GET", path, None).await
}

async fn req_post(addr: SocketAddr, path: &str, body: &str) -> std::io::Result<String> {
    http(addr, "POST", path, Some(body)).await
}

async fn http(
    addr: SocketAddr,
    method: &str,
    path: &str,
    body: Option<&str>,
) -> std::io::Result<String> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut stream = tokio::net::TcpStream::connect(addr).await?;
    let payload = body.unwrap_or("");
    let req = format!(
        "{method} {path} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",
        payload.len()
    );
    stream.write_all(req.as_bytes()).await?;
    let mut buf = Vec::new();
    stream.read_to_end(&mut buf).await?;
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

#[tokio::test]
async fn health_metrics_rooms_and_restart_restore() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("rooms.db");
    let (addr, shutdown) = spawn_server(db.clone()).await;

    let health = req_get(addr, "/healthz").await.unwrap();
    assert!(health.contains("200"));
    assert!(health.contains("\"status\":\"ok\"") || health.contains("\"status\": \"ok\""));

    let ready = req_get(addr, "/readyz").await.unwrap();
    assert!(ready.contains("200"));

    let created = req_post(addr, "/rooms", r#"{"room_id":"TABLE1"}"#)
        .await
        .unwrap();
    assert!(created.contains("TABLE1"));
    let created_again = req_post(addr, "/rooms", r#"{"room_id":"TABLE1"}"#)
        .await
        .unwrap();
    assert!(created_again.contains("TABLE1"));

    let url = format!("ws://{addr}/ws/TABLE1?player_id=p1&name=Aamir");
    let (mut ws, _) = tokio_tungstenite::connect_async(&url).await.unwrap();
    let welcome = ws.next().await.unwrap().unwrap();
    assert!(welcome.to_text().unwrap().contains("welcome"));
    ws.send(Message::Text(r#"{"type":"ping","t":1}"#.into()))
        .await
        .unwrap();
    let pong = ws.next().await.unwrap().unwrap();
    assert!(pong.to_text().unwrap().contains("pong"));

    let url2 = format!("ws://{addr}/ws/TABLE1?player_id=p2&name=Blair");
    let (mut ws2, _) = tokio_tungstenite::connect_async(&url2).await.unwrap();
    let _ = ws2.next().await.unwrap().unwrap();

    let metrics = req_get(addr, "/metrics").await.unwrap();
    assert!(metrics.contains("coup_active_rooms 1"));
    assert!(metrics.contains("coup_connected_players 2"));
    assert!(metrics.contains("coup_ws_latency_seconds"));

    let _ = req_post(addr, "/rooms/TABLE1/start", "{}").await.unwrap();
    let completed = req_post(addr, "/rooms/TABLE1/complete", "{}")
        .await
        .unwrap();
    assert!(completed.contains("completed"));
    let completed_again = req_post(addr, "/rooms/TABLE1/complete", "{}")
        .await
        .unwrap();
    assert!(completed_again.contains("completed"));

    let metrics = req_get(addr, "/metrics").await.unwrap();
    assert!(metrics.contains("coup_games_completed_total 1"));

    ws.close(None).await.ok();
    ws2.close(None).await.ok();
    tokio::time::sleep(Duration::from_millis(50)).await;

    shutdown.send(()).unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;

    let (addr2, shutdown2) = spawn_server(db).await;
    let restored = req_get(addr2, "/rooms/TABLE1").await.unwrap();
    assert!(restored.contains("TABLE1"));
    assert!(restored.contains("Aamir"));
    assert!(restored.contains("completed"));
    let _ = shutdown2.send(());
}

#[tokio::test]
async fn drain_marks_readyz_unavailable() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("rooms.db");
    let (addr, shutdown) = spawn_server(db).await;
    let _ = req_post(addr, "/rooms", r#"{"room_id":"DRAIN1"}"#)
        .await
        .unwrap();
    shutdown.send(()).unwrap();

    let mut saw_unready = false;
    for _ in 0..40 {
        if let Ok(resp) = req_get(addr, "/readyz").await {
            if resp.contains("503") || resp.contains("draining") || resp.contains("not_ready") {
                saw_unready = true;
                break;
            }
        } else {
            saw_unready = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert!(saw_unready, "readyz stayed ready during drain");
}
