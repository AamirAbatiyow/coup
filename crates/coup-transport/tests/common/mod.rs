#![allow(dead_code)]

use std::net::SocketAddr;
use std::time::Duration;

use coup_transport::{decode_payload, encode_payload, CompressionPolicy, Welcome};
use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

pub type ClientWs = WebSocketStream<MaybeTlsStream<TcpStream>>;

pub struct Connected {
    pub ws: ClientWs,
    pub client_id: u64,
    pub session: String,
    pub resumed: bool,
}

pub async fn connect(addr: SocketAddr, session: Option<&str>) -> Connected {
    let url = match session {
        Some(token) => format!("ws://{addr}/?session={token}"),
        None => format!("ws://{addr}/"),
    };
    let (mut ws, _) = tokio_tungstenite::connect_async(url)
        .await
        .expect("client handshake");
    let welcome = loop {
        let message = tokio::time::timeout(Duration::from_secs(2), ws.next())
            .await
            .expect("welcome timeout")
            .expect("welcome stream")
            .expect("welcome frame");
        if let Message::Text(text) = message {
            break Welcome::parse(&text).expect("welcome json");
        }
    };
    Connected {
        ws,
        client_id: welcome.0.get(),
        session: welcome.1.to_hex(),
        resumed: welcome.2,
    }
}

pub async fn send_payload(ws: &mut ClientWs, policy: CompressionPolicy, payload: &[u8]) {
    let frame = encode_payload(policy, payload);
    ws.send(Message::Binary(frame)).await.expect("send payload");
}

pub async fn recv_payload(
    ws: &mut ClientWs,
    policy: CompressionPolicy,
    max_payload_bytes: usize,
) -> Vec<u8> {
    loop {
        let message = tokio::time::timeout(Duration::from_secs(2), ws.next())
            .await
            .expect("payload timeout")
            .expect("payload stream")
            .expect("payload frame");
        match message {
            Message::Binary(frame) => {
                return decode_payload(policy, &frame, max_payload_bytes)
                    .expect("decode")
                    .to_vec();
            }
            Message::Ping(_) | Message::Pong(_) | Message::Text(_) => continue,
            other => panic!("unexpected {other:?}"),
        }
    }
}

pub async fn recv_raw_binary(ws: &mut ClientWs) -> Vec<u8> {
    loop {
        let message = tokio::time::timeout(Duration::from_secs(2), ws.next())
            .await
            .expect("binary timeout")
            .expect("binary stream")
            .expect("binary frame");
        match message {
            Message::Binary(frame) => return frame.to_vec(),
            Message::Ping(_) | Message::Pong(_) | Message::Text(_) => continue,
            other => panic!("unexpected {other:?}"),
        }
    }
}

pub async fn poll_once(ws: &mut ClientWs) {
    let _ = tokio::time::timeout(Duration::from_millis(200), ws.next()).await;
}
