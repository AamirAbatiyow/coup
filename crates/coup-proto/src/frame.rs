use crate::error::{ProtoError, HEADER_LEN, MAX_PAYLOAD_LEN};
use crate::model::{Codec, FrameKind, Seq};

pub const MAGIC: [u8; 2] = *b"CP";
pub const PROTOCOL_VERSION: u8 = 1;

/// Borrowed view of one wire frame. `payload` points into the input buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameRef<'a> {
    pub version: u8,
    pub codec: Codec,
    pub kind: FrameKind,
    pub flags: u8,
    pub seq: Seq,
    pub payload: &'a [u8],
}

impl<'a> FrameRef<'a> {
    /// Parse a header and borrow the payload. Does not copy payload bytes.
    pub fn parse(buf: &'a [u8]) -> Result<Self, ProtoError> {
        if buf.len() < HEADER_LEN {
            return Err(ProtoError::TruncatedHeader);
        }
        if buf[0..2] != MAGIC {
            return Err(ProtoError::BadMagic);
        }
        let version = buf[2];
        if version != PROTOCOL_VERSION {
            return Err(ProtoError::UnsupportedVersion(version));
        }
        let codec = Codec::from_u8(buf[3])?;
        let kind = FrameKind::from_u8(buf[4])?;
        let flags = buf[5];
        let seq = Seq(u32::from_le_bytes(buf[6..10].try_into().unwrap()));
        let payload_len = u32::from_le_bytes(buf[10..14].try_into().unwrap());
        if payload_len > MAX_PAYLOAD_LEN {
            return Err(ProtoError::PayloadTooLarge(payload_len));
        }
        let remaining = buf.len() - HEADER_LEN;
        if (payload_len as usize) > remaining {
            return Err(ProtoError::TruncatedPayload {
                declared: payload_len,
                remaining,
            });
        }
        if (payload_len as usize) != remaining {
            return Err(ProtoError::TrailingBytes);
        }
        Ok(Self {
            version,
            codec,
            kind,
            flags,
            seq,
            payload: &buf[HEADER_LEN..],
        })
    }

    pub fn payload_is_borrowed_from(&self, buf: &[u8]) -> bool {
        let buf_start = buf.as_ptr() as usize;
        let buf_end = buf_start + buf.len();
        let pay_start = self.payload.as_ptr() as usize;
        let pay_end = pay_start + self.payload.len();
        pay_start >= buf_start && pay_end <= buf_end
    }
}

/// Encode a complete frame into a new buffer.
pub fn encode_frame(
    codec: Codec,
    kind: FrameKind,
    seq: Seq,
    payload: &[u8],
) -> Result<Vec<u8>, ProtoError> {
    let payload_len = u32::try_from(payload.len()).unwrap_or(u32::MAX);
    if payload_len > MAX_PAYLOAD_LEN {
        return Err(ProtoError::PayloadTooLarge(payload_len));
    }
    let mut out = Vec::with_capacity(HEADER_LEN + payload.len());
    out.extend_from_slice(&MAGIC);
    out.push(PROTOCOL_VERSION);
    out.push(codec as u8);
    out.push(kind as u8);
    out.push(0);
    out.extend_from_slice(&seq.0.to_le_bytes());
    out.extend_from_slice(&payload_len.to_le_bytes());
    out.extend_from_slice(payload);
    Ok(out)
}
