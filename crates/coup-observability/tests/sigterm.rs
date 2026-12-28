use std::io::{Read, Write};
use std::net::TcpStream;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

fn bin() -> std::path::PathBuf {
    std::env::var("CARGO_BIN_EXE_coup-server")
        .map(Into::into)
        .unwrap_or_else(|_| {
            let mut path = std::env::current_exe().unwrap();
            path.pop();
            if path.ends_with("deps") {
                path.pop();
            }
            path.join("coup-server")
        })
}

fn http_get(addr: &str, path: &str) -> std::io::Result<String> {
    let mut stream = TcpStream::connect(addr)?;
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n"
    )?;
    let mut buf = String::new();
    stream.read_to_string(&mut buf)?;
    Ok(buf)
}

fn http_post(addr: &str, path: &str, body: &str) -> std::io::Result<String> {
    let mut stream = TcpStream::connect(addr)?;
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    write!(
        stream,
        "POST {path} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )?;
    let mut buf = String::new();
    stream.read_to_string(&mut buf)?;
    Ok(buf)
}

fn wait_http(addr: &str, path: &str) {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(5) {
        if http_get(addr, path)
            .map(|body| body.contains("200"))
            .unwrap_or(false)
        {
            return;
        }
        thread::sleep(Duration::from_millis(50));
    }
    panic!("timed out waiting for {path} on {addr}");
}

#[test]
fn sigterm_drains_and_sqlite_restores_room() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("rooms.db");
    let addr = "127.0.0.1:18085";

    let mut child = Command::new(bin())
        .env("COUP_BIND", addr)
        .env("COUP_SNAPSHOT_STORE", "sqlite")
        .env("COUP_SNAPSHOT_PATH", &db)
        .env("COUP_LOG_FORMAT", "pretty")
        .env("RUST_LOG", "warn")
        .env("COUP_DRAIN_TIMEOUT_SECS", "3")
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn coup-server");

    wait_http(addr, "/readyz");
    let created = http_post(addr, "/rooms", r#"{"room_id":"KEEP01"}"#).unwrap();
    assert!(created.contains("KEEP01"), "{created}");

    // Hold a socket open so drain cannot finish before /readyz flips.
    let mut ws = TcpStream::connect(addr).unwrap();
    write!(
        ws,
        "GET /ws/KEEP01?player_id=p1&name=Aamir HTTP/1.1\r\nHost: localhost\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n"
    )
    .unwrap();
    let mut handshake = [0u8; 512];
    let _ = ws.read(&mut handshake).unwrap();

    let pid = child.id();
    let status = Command::new("kill")
        .args(["-TERM", &pid.to_string()])
        .status()
        .unwrap();
    assert!(status.success());

    let start = Instant::now();
    let mut unready = false;
    while start.elapsed() < Duration::from_secs(3) {
        match http_get(addr, "/readyz") {
            Ok(body) if body.contains("503") || body.contains("draining") => {
                unready = true;
                break;
            }
            Ok(_) => thread::sleep(Duration::from_millis(20)),
            Err(_) => thread::sleep(Duration::from_millis(20)),
        }
    }
    assert!(
        unready,
        "readyz never reported drain while a socket was open"
    );

    drop(ws);
    let exit = child.wait().expect("wait coup-server");
    assert!(exit.success(), "server exit: {exit:?}");

    let mut child = Command::new(bin())
        .env("COUP_BIND", addr)
        .env("COUP_SNAPSHOT_STORE", "sqlite")
        .env("COUP_SNAPSHOT_PATH", &db)
        .env("COUP_LOG_FORMAT", "pretty")
        .env("RUST_LOG", "warn")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    wait_http(addr, "/readyz");
    let restored = http_get(addr, "/rooms/KEEP01").unwrap();
    assert!(restored.contains("KEEP01"), "{restored}");
    let _ = Command::new("kill")
        .args(["-TERM", &child.id().to_string()])
        .status();
    let _ = child.wait();
}
