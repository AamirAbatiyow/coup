use std::sync::Arc;

use bytes::Bytes;
use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tokio::time::{timeout, Duration};
use tokio_tungstenite::tungstenite::handshake::server::{Request, Response};
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::WebSocketStream;

use crate::compress::{decode_payload, encode_payload};
use crate::hub::{Control, InboundEvent, Inner};
use crate::protocol::{session_from_query, Welcome};
use crate::queue::OutboundQueue;
use crate::session::{nonce_from_pong, ping_payload, LeaveReason, SessionTick};

pub(crate) async fn serve_tcp(inner: Arc<Inner>, stream: TcpStream) {
    let _ = stream.set_nodelay(true);
    let ws_config = WebSocketConfig::default()
        .write_buffer_size(inner.config.write_buffer_size)
        .max_write_buffer_size(inner.config.max_write_buffer_size)
        .max_message_size(Some(inner.config.max_payload_bytes.saturating_add(64)))
        .max_frame_size(Some(inner.config.max_payload_bytes.saturating_add(64)));

    let mut presented = None;
    let callback = |req: &Request, response: Response| {
        presented = session_from_query(req.uri().query());
        Ok(response)
    };

    let ws =
        match tokio_tungstenite::accept_hdr_async_with_config(stream, callback, Some(ws_config))
            .await
        {
            Ok(ws) => ws,
            Err(_) => return,
        };

    serve_ws(inner, ws, presented).await;
}

async fn serve_ws(
    inner: Arc<Inner>,
    ws: WebSocketStream<TcpStream>,
    presented: Option<crate::ids::SessionToken>,
) {
    let (control_tx, control_rx) = mpsc::unbounded_channel();
    let (client, token, generation, queue, resumed) = inner.attach(presented, control_tx.clone());
    let welcome = Welcome::new(client, token, resumed);
    let welcome_text = serde_json::to_string(&welcome).unwrap_or_else(|_| "{}".to_string());
    let _ = control_tx.send(Control::Welcome(welcome_text));
    inner.emit(InboundEvent::Joined { client, resumed });

    let (write, mut read) = ws.split();
    let writer = tokio::spawn(write_loop(
        inner.clone(),
        client,
        generation,
        queue,
        control_rx,
        write,
    ));

    let tick_every = inner
        .config
        .ping_interval
        .min(inner.config.pong_timeout)
        .min(inner.config.disconnect_grace)
        / 2;
    let tick_every = if tick_every.is_zero() {
        Duration::from_millis(10)
    } else {
        tick_every
    };

    loop {
        if !inner.generation_matches(client, generation) {
            break;
        }
        tokio::select! {
            next = read.next() => {
                match next {
                    Some(Ok(message)) => {
                        if !handle_message(&inner, client, generation, &control_tx, message).await {
                            break;
                        }
                    }
                    Some(Err(_)) | None => break,
                }
            }
            _ = tokio::time::sleep(tick_every) => {
                match inner.tick_live(client, generation) {
                    SessionTick::Idle | SessionTick::EnterGrace { .. } => {}
                    SessionTick::SendPing { nonce } => {
                        let _ = control_tx.send(Control::Ping(ping_payload(nonce)));
                    }
                    SessionTick::Close { reason } => {
                        inner.close_client(client, reason);
                        break;
                    }
                }
            }
        }
    }

    let _ = control_tx.send(Control::Close);
    let _ = writer.await;
    if inner.generation_matches(client, generation) {
        inner.socket_closed(client, generation);
    }
}

async fn handle_message(
    inner: &Inner,
    client: crate::ids::ClientId,
    generation: u64,
    control: &mpsc::UnboundedSender<Control>,
    message: Message,
) -> bool {
    match message {
        Message::Ping(payload) => {
            let _ = control.send(Control::Pong(payload));
            true
        }
        Message::Pong(payload) => {
            if let Some(nonce) = nonce_from_pong(&payload) {
                inner.on_pong(client, generation, nonce);
            } else {
                inner.mark_live_activity(client, generation);
            }
            true
        }
        Message::Close(_) => false,
        Message::Frame(_) => true,
        Message::Text(_) => true,
        Message::Binary(frame) => {
            match decode_payload(
                inner.config.compression,
                &frame,
                inner.config.max_payload_bytes,
            ) {
                Ok(bytes) => {
                    inner.mark_live_activity(client, generation);
                    inner.emit(InboundEvent::Payload { client, bytes });
                    true
                }
                Err(_) => {
                    inner.close_client(client, LeaveReason::Protocol);
                    false
                }
            }
        }
    }
}

async fn write_loop(
    inner: Arc<Inner>,
    client: crate::ids::ClientId,
    generation: u64,
    queue: Arc<OutboundQueue>,
    mut control: mpsc::UnboundedReceiver<Control>,
    mut write: futures_util::stream::SplitSink<WebSocketStream<TcpStream>, Message>,
) {
    let stall = inner.config.pong_timeout + inner.config.disconnect_grace;
    loop {
        if !inner.generation_matches(client, generation) {
            break;
        }
        tokio::select! {
            biased;
            ctrl = control.recv() => {
                match ctrl {
                    Some(Control::Welcome(text)) => {
                        if send_with_stall(&mut write, Message::Text(text.into()), stall).await.is_err() {
                            break;
                        }
                    }
                    Some(Control::Ping(payload)) => {
                        if send_with_stall(&mut write, Message::Ping(Bytes::copy_from_slice(&payload)), stall).await.is_err() {
                            break;
                        }
                    }
                    Some(Control::Pong(payload)) => {
                        if send_with_stall(&mut write, Message::Pong(payload), stall).await.is_err() {
                            break;
                        }
                    }
                    Some(Control::Close) | None => break,
                }
            }
            payload = queue.pop() => {
                let Some(payload) = payload else { break; };
                let frame = encode_payload(inner.config.compression, &payload);
                if send_with_stall(&mut write, Message::Binary(frame), stall).await.is_err() {
                    break;
                }
            }
        }
    }
    let _ = write.close().await;
}

async fn send_with_stall(
    write: &mut futures_util::stream::SplitSink<WebSocketStream<TcpStream>, Message>,
    message: Message,
    stall: Duration,
) -> Result<(), ()> {
    match timeout(stall, write.send(message)).await {
        Ok(Ok(())) => Ok(()),
        _ => Err(()),
    }
}
