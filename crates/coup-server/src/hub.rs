use std::sync::Arc;

use dashmap::DashMap;
use rand::Rng;
use tokio::sync::oneshot;

use crate::protocol::{ClientMsg, ServerMsg};
use crate::room::{spawn_room, Config, RoomHandle, RoomMsg, Seated};

const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ";

pub struct Hub {
    rooms: DashMap<String, RoomHandle>,
    config: Config,
}

impl Hub {
    pub fn new(config: Config) -> Arc<Self> {
        Arc::new(Self {
            rooms: DashMap::new(),
            config,
        })
    }

    pub fn remove(&self, code: &str) {
        self.rooms.remove(code);
    }

    pub fn get(&self, code: &str) -> Option<RoomHandle> {
        self.rooms.get(code).map(|r| r.clone())
    }

    pub async fn handshake(
        self: &Arc<Self>,
        msg: ClientMsg,
        outbound: tokio::sync::mpsc::Sender<ServerMsg>,
        conn: u64,
    ) -> Result<Seated, ServerMsg> {
        match &msg {
            ClientMsg::Create { .. } => {
                let code = self.alloc_code();
                let handle = spawn_room(code.clone(), self.config.clone(), Arc::clone(self));
                self.rooms.insert(code.clone(), handle.clone());
                match send_handshake(&handle, msg, outbound, conn).await {
                    Ok(seated) => Ok(seated),
                    Err(err) => {
                        self.rooms.remove(&code);
                        Err(err)
                    }
                }
            }
            ClientMsg::Join {
                code, command_id, ..
            }
            | ClientMsg::Reconnect {
                code, command_id, ..
            } => {
                let code = normalize_code(code).ok_or_else(|| {
                    ServerMsg::error(command_id, "bad_code", "room code must be 4 letters")
                })?;
                let Some(handle) = self.get(&code) else {
                    return Err(ServerMsg::error(command_id, "no_room", "room not found"));
                };
                send_handshake(&handle, msg, outbound, conn).await
            }
            _ => Err(ServerMsg::error(
                msg.command_id(),
                "handshake_required",
                "create, join, or reconnect first",
            )),
        }
    }

    fn alloc_code(&self) -> String {
        let mut rng = rand::thread_rng();
        loop {
            let code: String = (0..4)
                .map(|_| ALPHABET[rng.gen_range(0..ALPHABET.len())] as char)
                .collect();
            if !self.rooms.contains_key(&code) {
                return code;
            }
        }
    }
}

async fn send_handshake(
    handle: &RoomHandle,
    msg: ClientMsg,
    outbound: tokio::sync::mpsc::Sender<ServerMsg>,
    conn: u64,
) -> Result<Seated, ServerMsg> {
    let command_id = msg.command_id().to_string();
    let (tx, rx) = oneshot::channel();
    handle
        .tx
        .send(RoomMsg::Handshake {
            msg,
            outbound,
            conn,
            reply: tx,
        })
        .await
        .map_err(|_| ServerMsg::error(&command_id, "room_gone", "room closed"))?;
    rx.await
        .unwrap_or_else(|_| Err(ServerMsg::error(command_id, "room_gone", "room closed")))
}

pub fn normalize_code(raw: &str) -> Option<String> {
    let code = raw.trim().to_ascii_uppercase();
    if code.len() == 4 && code.bytes().all(|b| ALPHABET.contains(&b)) {
        Some(code)
    } else {
        None
    }
}
