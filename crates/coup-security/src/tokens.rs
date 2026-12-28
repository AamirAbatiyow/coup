use getrandom::getrandom;
use subtle::ConstantTimeEq;

const ROOM_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

pub fn room_code(len: usize) -> String {
    let mut out = String::with_capacity(len);
    while out.len() < len {
        let mut buf = [0u8; 32];
        fill(&mut buf);
        for byte in buf {
            if out.len() == len {
                break;
            }
            let limit = 256 - (256 % ROOM_ALPHABET.len());
            if (byte as usize) < limit {
                out.push(ROOM_ALPHABET[(byte as usize) % ROOM_ALPHABET.len()] as char);
            }
        }
    }
    out
}

pub fn session_token(nbytes: usize) -> String {
    random_hex(nbytes)
}

pub fn player_id() -> String {
    random_hex(16)
}

pub fn card_id() -> String {
    random_hex(8)
}

pub fn constant_time_eq(left: &str, right: &str) -> bool {
    let left = left.as_bytes();
    let right = right.as_bytes();
    if left.len() != right.len() {
        let _ = left.ct_eq(left);
        return false;
    }
    left.ct_eq(right).into()
}

fn random_hex(nbytes: usize) -> String {
    let mut buf = vec![0u8; nbytes];
    fill(&mut buf);
    to_hex(&buf)
}

fn fill(buf: &mut [u8]) {
    getrandom(buf).expect("os csprng");
}

fn to_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn room_codes_use_unambiguous_alphabet() {
        let code = room_code(6);
        assert_eq!(code.len(), 6);
        assert!(code.bytes().all(|b| ROOM_ALPHABET.contains(&b)));
    }

    #[test]
    fn session_tokens_are_unique_hex() {
        let mut seen = HashSet::new();
        for _ in 0..64 {
            let token = session_token(32);
            assert_eq!(token.len(), 64);
            assert!(token.bytes().all(|b| b.is_ascii_hexdigit()));
            assert!(seen.insert(token));
        }
    }

    #[test]
    fn constant_time_eq_matches_equal_tokens() {
        assert!(constant_time_eq("abcd", "abcd"));
        assert!(!constant_time_eq("abcd", "abce"));
        assert!(!constant_time_eq("abcd", "abc"));
    }
}
