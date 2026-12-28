use bytes::{BufMut, Bytes, BytesMut};
use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use flate2::Compression;
use std::io::{Read, Write};

use crate::config::CompressionPolicy;

const FLAG_RAW: u8 = 0;
const FLAG_DEFLATE: u8 = 1;

pub fn encode_payload(policy: CompressionPolicy, payload: &[u8]) -> Bytes {
    match policy {
        CompressionPolicy::Off => Bytes::copy_from_slice(payload),
        CompressionPolicy::PerMessage { min_bytes } => {
            if payload.len() < min_bytes {
                return framed(FLAG_RAW, payload);
            }
            match deflate(payload) {
                Some(compressed) if compressed.len() < payload.len() => {
                    framed(FLAG_DEFLATE, &compressed)
                }
                _ => framed(FLAG_RAW, payload),
            }
        }
    }
}

pub fn decode_payload(
    policy: CompressionPolicy,
    frame: &[u8],
    max_payload_bytes: usize,
) -> Result<Bytes, PayloadCodecError> {
    match policy {
        CompressionPolicy::Off => {
            if frame.len() > max_payload_bytes {
                return Err(PayloadCodecError::TooLarge);
            }
            Ok(Bytes::copy_from_slice(frame))
        }
        CompressionPolicy::PerMessage { .. } => {
            let Some((&flag, rest)) = frame.split_first() else {
                return Err(PayloadCodecError::Empty);
            };
            match flag {
                FLAG_RAW => {
                    if rest.len() > max_payload_bytes {
                        return Err(PayloadCodecError::TooLarge);
                    }
                    Ok(Bytes::copy_from_slice(rest))
                }
                FLAG_DEFLATE => inflate(rest, max_payload_bytes),
                _ => Err(PayloadCodecError::UnknownFlag),
            }
        }
    }
}

fn framed(flag: u8, payload: &[u8]) -> Bytes {
    let mut out = BytesMut::with_capacity(1 + payload.len());
    out.put_u8(flag);
    out.extend_from_slice(payload);
    out.freeze()
}

fn deflate(payload: &[u8]) -> Option<Vec<u8>> {
    let mut encoder = DeflateEncoder::new(Vec::new(), Compression::fast());
    encoder.write_all(payload).ok()?;
    encoder.finish().ok()
}

fn inflate(payload: &[u8], max_payload_bytes: usize) -> Result<Bytes, PayloadCodecError> {
    let mut decoder = DeflateDecoder::new(payload);
    let mut out = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        let n = decoder
            .read(&mut buf)
            .map_err(|_| PayloadCodecError::Corrupt)?;
        if n == 0 {
            break;
        }
        if out.len() + n > max_payload_bytes {
            return Err(PayloadCodecError::TooLarge);
        }
        out.extend_from_slice(&buf[..n]);
    }
    Ok(Bytes::from(out))
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum PayloadCodecError {
    Empty,
    UnknownFlag,
    Corrupt,
    TooLarge,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_payload_stays_raw_when_under_threshold() {
        let policy = CompressionPolicy::PerMessage { min_bytes: 64 };
        let encoded = encode_payload(policy, b"coup");
        assert_eq!(encoded[0], FLAG_RAW);
        let decoded = decode_payload(policy, &encoded, 1024).unwrap();
        assert_eq!(&decoded[..], b"coup");
    }

    #[test]
    fn large_repetitive_payload_compresses_and_round_trips() {
        let policy = CompressionPolicy::PerMessage { min_bytes: 64 };
        let payload = vec![7u8; 4096];
        let encoded = encode_payload(policy, &payload);
        assert_eq!(encoded[0], FLAG_DEFLATE);
        assert!(encoded.len() < payload.len());
        let decoded = decode_payload(policy, &encoded, 8192).unwrap();
        assert_eq!(&decoded[..], payload.as_slice());
    }
}
