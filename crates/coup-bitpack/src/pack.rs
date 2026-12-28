//! Bit packing for [`crate::PackedState`].
//!
//! Layout (little-endian bit cursor across `[u64; 6]`):
//! - 6 players × 18 bits: coins(6) live0(3) live1(3) rev0(3) rev1(3)
//! - court_n(4) + 15 court cards × 3 bits
//! - exch_n(3) + 4 exchange cards × 3 bits
//! - control fields, treasury, bank, winner, paid flag
//! - 64-bit RNG state
//!
//! Total used bits are well under 384, so the packed image is 48 bytes.

use crate::types::*;
use crate::work::Work;

/// Number of `u64` words in a packed state. 6 × 8 = 48 bytes.
pub const PACK_WORDS: usize = 6;

struct Cursor {
    bit: u32,
}

impl Cursor {
    const fn new() -> Self {
        Self { bit: 0 }
    }

    fn write(&mut self, words: &mut [u64; PACK_WORDS], value: u64, width: u32) {
        debug_assert!(width > 0 && width <= 64);
        debug_assert!(self.bit + width <= (PACK_WORDS as u32) * 64);
        let mask = if width == 64 {
            u64::MAX
        } else {
            (1u64 << width) - 1
        };
        let value = value & mask;
        let mut remaining = width;
        let mut v = value;
        while remaining > 0 {
            let word = (self.bit / 64) as usize;
            let offset = self.bit % 64;
            let space = 64 - offset;
            let take = remaining.min(space);
            let chunk_mask = if take == 64 {
                u64::MAX
            } else {
                (1u64 << take) - 1
            };
            words[word] |= (v & chunk_mask) << offset;
            v >>= take;
            self.bit += take;
            remaining -= take;
        }
    }

    fn read(&mut self, words: &[u64; PACK_WORDS], width: u32) -> u64 {
        debug_assert!(width > 0 && width <= 64);
        debug_assert!(self.bit + width <= (PACK_WORDS as u32) * 64);
        let mut remaining = width;
        let mut out = 0u64;
        let mut shift = 0u32;
        while remaining > 0 {
            let word = (self.bit / 64) as usize;
            let offset = self.bit % 64;
            let space = 64 - offset;
            let take = remaining.min(space);
            let chunk_mask = if take == 64 {
                u64::MAX
            } else {
                (1u64 << take) - 1
            };
            let chunk = (words[word] >> offset) & chunk_mask;
            out |= chunk << shift;
            shift += take;
            self.bit += take;
            remaining -= take;
        }
        out
    }
}

/// Pack a working state into 6 words.
pub fn pack_work(work: &Work) -> [u64; PACK_WORDS] {
    let mut words = [0u64; PACK_WORDS];
    let mut c = Cursor::new();
    for p in 0..MAX_PLAYERS {
        c.write(&mut words, work.coins[p] as u64, 6);
        c.write(&mut words, work.live[p][0] as u64, 3);
        c.write(&mut words, work.live[p][1] as u64, 3);
        c.write(&mut words, work.revealed[p][0] as u64, 3);
        c.write(&mut words, work.revealed[p][1] as u64, 3);
    }
    c.write(&mut words, work.court_n as u64, 4);
    for i in 0..15 {
        c.write(&mut words, work.court[i] as u64, 3);
    }
    c.write(&mut words, work.exch_n as u64, 3);
    for i in 0..4 {
        c.write(&mut words, work.exch[i] as u64, 3);
    }
    c.write(&mut words, work.n as u64, 3);
    c.write(&mut words, work.current as u64, 3);
    c.write(&mut words, work.phase as u8 as u64, 3);
    c.write(&mut words, work.action as u8 as u64, 3);
    c.write(&mut words, work.actor as u64, 3);
    c.write(&mut words, work.target as u64, 3);
    c.write(&mut words, work.claimant as u64, 3);
    c.write(&mut words, work.claim_role as u64, 3);
    c.write(&mut words, work.claim_source as u8 as u64, 1);
    c.write(&mut words, work.challenger as u64, 3);
    c.write(&mut words, work.blocker as u64, 3);
    c.write(&mut words, work.block_role as u64, 3);
    c.write(&mut words, work.pending as u64, 6);
    c.write(&mut words, work.cont as u8 as u64, 3);
    c.write(&mut words, work.lose_player as u64, 3);
    c.write(&mut words, work.treasury as u64, 6);
    c.write(&mut words, work.bank as u64, 6);
    c.write(&mut words, work.winner as u64, 3);
    c.write(&mut words, work.paid as u64, 1);
    c.write(&mut words, work.rng, 64);
    words
}

/// Unpack 6 words into a working state. Returns `None` on corrupt bits.
pub fn unpack_work(words: &[u64; PACK_WORDS]) -> Option<Work> {
    let mut c = Cursor::new();
    let mut work = Work::empty();
    for p in 0..MAX_PLAYERS {
        work.coins[p] = c.read(words, 6) as u8;
        work.live[p][0] = c.read(words, 3) as u8;
        work.live[p][1] = c.read(words, 3) as u8;
        work.revealed[p][0] = c.read(words, 3) as u8;
        work.revealed[p][1] = c.read(words, 3) as u8;
        if work.live[p][0] > 5
            || work.live[p][1] > 5
            || work.revealed[p][0] > 5
            || work.revealed[p][1] > 5
        {
            return None;
        }
    }
    work.court_n = c.read(words, 4) as u8;
    if work.court_n > 15 {
        return None;
    }
    for i in 0..15 {
        work.court[i] = c.read(words, 3) as u8;
        if work.court[i] > 5 {
            return None;
        }
    }
    work.exch_n = c.read(words, 3) as u8;
    if work.exch_n > 4 {
        return None;
    }
    for i in 0..4 {
        work.exch[i] = c.read(words, 3) as u8;
        if work.exch[i] > 5 {
            return None;
        }
    }
    work.n = c.read(words, 3) as u8;
    work.current = c.read(words, 3) as u8;
    work.phase = Phase::from_packed(c.read(words, 3) as u8)?;
    work.action = ActionKind::from_packed(c.read(words, 3) as u8)?;
    work.actor = c.read(words, 3) as u8;
    work.target = c.read(words, 3) as u8;
    work.claimant = c.read(words, 3) as u8;
    work.claim_role = c.read(words, 3) as u8;
    work.claim_source = if c.read(words, 1) == 0 {
        ClaimSource::Action
    } else {
        ClaimSource::Block
    };
    work.challenger = c.read(words, 3) as u8;
    work.blocker = c.read(words, 3) as u8;
    work.block_role = c.read(words, 3) as u8;
    work.pending = c.read(words, 6) as u8;
    work.cont = Continuation::from_packed(c.read(words, 3) as u8)?;
    work.lose_player = c.read(words, 3) as u8;
    work.treasury = c.read(words, 6) as u8;
    work.bank = c.read(words, 6) as u8;
    work.winner = c.read(words, 3) as u8;
    work.paid = c.read(words, 1) != 0;
    work.rng = c.read(words, 64);
    if work.n != 0 && !(2..=6).contains(&work.n) {
        return None;
    }
    Some(work)
}

/// Bits consumed by the packer. Used by tests and the README numbers.
pub const fn packed_bit_count() -> u32 {
    let players = 6 * 18;
    let court = 4 + 15 * 3;
    let exch = 3 + 4 * 3;
    let control = 3 + 3 + 3 + 3 + 3 + 3 + 3 + 3 + 1 + 3 + 3 + 3 + 6 + 3 + 3 + 6 + 6 + 3 + 1;
    players + court + exch + control + 64
}
