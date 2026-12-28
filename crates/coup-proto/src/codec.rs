use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::error::ProtoError;
use crate::frame::{encode_frame, FrameRef};
use crate::model::{
    AckMsg, Codec, CommandMsg, DeltaBody, ErrorMsg, FrameKind, Hello, HelloAck, Payload, ResyncMsg,
    Seq, SnapshotBody,
};

pub fn encode_value<T: Serialize>(codec: Codec, value: &T) -> Result<Vec<u8>, ProtoError> {
    match codec {
        Codec::Json => serde_json::to_vec(value).map_err(|err| ProtoError::Json(err.to_string())),
        Codec::Postcard => {
            postcard::to_allocvec(value).map_err(|err| ProtoError::Postcard(err.to_string()))
        }
    }
}

pub fn decode_value<T: DeserializeOwned>(codec: Codec, bytes: &[u8]) -> Result<T, ProtoError> {
    match codec {
        Codec::Json => {
            serde_json::from_slice(bytes).map_err(|err| ProtoError::Json(err.to_string()))
        }
        Codec::Postcard => {
            postcard::from_bytes(bytes).map_err(|err| ProtoError::Postcard(err.to_string()))
        }
    }
}

pub fn encode_payload(codec: Codec, seq: Seq, payload: &Payload) -> Result<Vec<u8>, ProtoError> {
    let (kind, bytes) = match payload {
        Payload::Hello(body) => (FrameKind::Hello, encode_value(codec, body)?),
        Payload::HelloAck(body) => (FrameKind::HelloAck, encode_value(codec, body)?),
        Payload::Snapshot(body) => (FrameKind::Snapshot, encode_value(codec, body)?),
        Payload::Delta(body) => (FrameKind::Delta, encode_value(codec, body)?),
        Payload::Command(body) => (FrameKind::Command, encode_value(codec, body)?),
        Payload::Ack(body) => (FrameKind::Ack, encode_value(codec, body)?),
        Payload::Resync(body) => (FrameKind::Resync, encode_value(codec, body)?),
        Payload::Error(body) => (FrameKind::Error, encode_value(codec, body)?),
    };
    encode_frame(codec, kind, seq, &bytes)
}

pub fn decode_frame(buf: &[u8]) -> Result<(FrameRef<'_>, Payload), ProtoError> {
    let frame = FrameRef::parse(buf)?;
    let payload = decode_payload(frame.codec, frame.kind, frame.payload)?;
    Ok((frame, payload))
}

pub fn decode_payload(codec: Codec, kind: FrameKind, bytes: &[u8]) -> Result<Payload, ProtoError> {
    Ok(match kind {
        FrameKind::Hello => Payload::Hello(decode_value::<Hello>(codec, bytes)?),
        FrameKind::HelloAck => Payload::HelloAck(decode_value::<HelloAck>(codec, bytes)?),
        FrameKind::Snapshot => Payload::Snapshot(decode_value::<SnapshotBody>(codec, bytes)?),
        FrameKind::Delta => Payload::Delta(decode_value::<DeltaBody>(codec, bytes)?),
        FrameKind::Command => Payload::Command(decode_value::<CommandMsg>(codec, bytes)?),
        FrameKind::Ack => Payload::Ack(decode_value::<AckMsg>(codec, bytes)?),
        FrameKind::Resync => Payload::Resync(decode_value::<ResyncMsg>(codec, bytes)?),
        FrameKind::Error => Payload::Error(decode_value::<ErrorMsg>(codec, bytes)?),
    })
}

/// JSON text fallback used by clients that cannot read binary frames.
/// The object carries the same seq, kind, and body as a binary frame.
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct JsonEnvelope {
    v: u8,
    seq: u32,
    kind: FrameKind,
    body: serde_json::Value,
}

pub fn encode_json_text(seq: Seq, payload: &Payload) -> Result<String, ProtoError> {
    let (kind, body) = payload_json(payload)?;
    let env = JsonEnvelope {
        v: crate::frame::PROTOCOL_VERSION,
        seq: seq.0,
        kind,
        body,
    };
    serde_json::to_string(&env).map_err(|err| ProtoError::Json(err.to_string()))
}

pub fn decode_json_text(text: &str) -> Result<(Seq, Payload), ProtoError> {
    let env: JsonEnvelope =
        serde_json::from_str(text).map_err(|err| ProtoError::Json(err.to_string()))?;
    if env.v != crate::frame::PROTOCOL_VERSION {
        return Err(ProtoError::UnsupportedVersion(env.v));
    }
    let bytes = serde_json::to_vec(&env.body).map_err(|err| ProtoError::Json(err.to_string()))?;
    let payload = decode_payload(Codec::Json, env.kind, &bytes)?;
    Ok((Seq(env.seq), payload))
}

fn payload_json(payload: &Payload) -> Result<(FrameKind, serde_json::Value), ProtoError> {
    let (kind, value) = match payload {
        Payload::Hello(body) => (FrameKind::Hello, serde_json::to_value(body)),
        Payload::HelloAck(body) => (FrameKind::HelloAck, serde_json::to_value(body)),
        Payload::Snapshot(body) => (FrameKind::Snapshot, serde_json::to_value(body)),
        Payload::Delta(body) => (FrameKind::Delta, serde_json::to_value(body)),
        Payload::Command(body) => (FrameKind::Command, serde_json::to_value(body)),
        Payload::Ack(body) => (FrameKind::Ack, serde_json::to_value(body)),
        Payload::Resync(body) => (FrameKind::Resync, serde_json::to_value(body)),
        Payload::Error(body) => (FrameKind::Error, serde_json::to_value(body)),
    };
    let value = value.map_err(|err| ProtoError::Json(err.to_string()))?;
    Ok((kind, value))
}
