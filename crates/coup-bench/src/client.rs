use std::time::{Duration, Instant};

use anyhow::{anyhow, Context};
use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

use coup_core::{decode_server, encode_client, ClientMsg, Codec, ServerMsg};

pub struct Client {
    ws: WebSocketStream<MaybeTlsStream<TcpStream>>,
    codec: Codec,
}

impl Client {
    pub async fn connect(url: &str, codec: Codec) -> anyhow::Result<Self> {
        let (ws, _) = tokio_tungstenite::connect_async(url)
            .await
            .with_context(|| format!("connect {url}"))?;
        Ok(Self { ws, codec })
    }

    pub async fn send(&mut self, msg: &ClientMsg) -> anyhow::Result<()> {
        let bytes = encode_client(self.codec, msg).map_err(|e| anyhow!(e))?;
        let frame = match self.codec {
            Codec::Json => Message::Text(String::from_utf8(bytes)?),
            Codec::Bin => Message::Binary(bytes),
        };
        self.ws.send(frame).await?;
        Ok(())
    }

    pub async fn recv(&mut self) -> anyhow::Result<(ServerMsg, Vec<u8>)> {
        loop {
            let msg = self
                .ws
                .next()
                .await
                .ok_or_else(|| anyhow!("socket closed"))??;
            let bytes = match msg {
                Message::Text(t) => t.into_bytes(),
                Message::Binary(b) => b,
                Message::Ping(_) | Message::Pong(_) | Message::Frame(_) => continue,
                Message::Close(_) => anyhow::bail!("socket closed"),
            };
            let parsed = decode_server(self.codec, &bytes).map_err(|e| anyhow!(e))?;
            return Ok((parsed, bytes));
        }
    }

    pub async fn recv_timeout(
        &mut self,
        timeout: Duration,
    ) -> anyhow::Result<(ServerMsg, Vec<u8>)> {
        tokio::time::timeout(timeout, self.recv())
            .await
            .map_err(|_| anyhow!("recv timeout"))?
    }

    pub async fn ping_rtt(&mut self, nonce: u64) -> anyhow::Result<Duration> {
        let start = Instant::now();
        self.send(&ClientMsg::Ping { nonce }).await?;
        loop {
            let (msg, _) = self.recv_timeout(Duration::from_secs(5)).await?;
            match msg {
                ServerMsg::Pong { nonce: n } if n == nonce => return Ok(start.elapsed()),
                ServerMsg::Err { msg } => anyhow::bail!(msg),
                _ => continue,
            }
        }
    }
}
