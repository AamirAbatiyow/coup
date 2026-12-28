use serde::{de::DeserializeOwned, Serialize};

use crate::protocol::{ClientMsg, ServerMsg};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Codec {
    Json,
    Bin,
}

impl Codec {
    pub fn parse(s: &str) -> Self {
        match s {
            "bin" | "binary" | "bincode" => Codec::Bin,
            _ => Codec::Json,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Codec::Json => "json",
            Codec::Bin => "bin",
        }
    }
}

pub fn encode_client(codec: Codec, msg: &ClientMsg) -> Result<Vec<u8>, String> {
    encode(codec, msg)
}

pub fn encode_server(codec: Codec, msg: &ServerMsg) -> Result<Vec<u8>, String> {
    encode(codec, msg)
}

pub fn decode_client(codec: Codec, bytes: &[u8]) -> Result<ClientMsg, String> {
    decode(codec, bytes)
}

pub fn decode_server(codec: Codec, bytes: &[u8]) -> Result<ServerMsg, String> {
    decode(codec, bytes)
}

fn encode<T: Serialize>(codec: Codec, msg: &T) -> Result<Vec<u8>, String> {
    match codec {
        Codec::Json => serde_json::to_vec(msg).map_err(|e| e.to_string()),
        Codec::Bin => bincode::serialize(msg).map_err(|e| e.to_string()),
    }
}

fn decode<T: DeserializeOwned>(codec: Codec, bytes: &[u8]) -> Result<T, String> {
    match codec {
        Codec::Json => serde_json::from_slice(bytes).map_err(|e| e.to_string()),
        Codec::Bin => bincode::deserialize(bytes).map_err(|e| e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{new_game, Command};
    use crate::protocol::{ClientMsg, ServerMsg};
    use crate::view::project;

    #[test]
    fn json_and_bin_roundtrip_client_and_state() {
        let cmd = ClientMsg::Cmd { cmd: Command::Pass };
        for codec in [Codec::Json, Codec::Bin] {
            let bytes = encode_client(codec, &cmd).unwrap();
            let back = decode_client(codec, &bytes).unwrap();
            match back {
                ClientMsg::Cmd { cmd: Command::Pass } => {}
                other => panic!("unexpected {other:?} for {codec:?}"),
            }
        }
        let game = new_game(4, 1);
        let msg = ServerMsg::State {
            view: project(&game, 0),
        };
        for codec in [Codec::Json, Codec::Bin] {
            let bytes = encode_server(codec, &msg).unwrap();
            let back = decode_server(codec, &bytes).unwrap();
            match back {
                ServerMsg::State { view } => assert_eq!(view.you, 0),
                other => panic!("unexpected {other:?} for {codec:?}"),
            }
        }
    }
}
