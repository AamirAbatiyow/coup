//! SplitMix64 RNG stored inside the packed state. No heap, fully deterministic.

/// Mix a seed so that `0` is a usable SplitMix64 state.
#[inline]
pub const fn seed_state(seed: u64) -> u64 {
    seed ^ 0x9E37_79B9_7F4A_7C15
}

/// Advance SplitMix64 and return the next `u64`.
#[inline]
pub fn next_u64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Uniform integer in `0..max_exclusive`. `max_exclusive` must be > 0.
#[inline]
pub fn random_index(state: &mut u64, max_exclusive: u8) -> u8 {
    debug_assert!(max_exclusive > 0);
    // Rejection sampling avoids modulo bias for small bounds.
    let bound = max_exclusive as u64;
    let threshold = bound.wrapping_neg() % bound;
    loop {
        let r = next_u64(state);
        if r >= threshold {
            return (r % bound) as u8;
        }
    }
}

/// Fisher-Yates shuffle of `cards[..len]`.
#[inline]
pub fn shuffle(cards: &mut [u8], len: u8, rng: &mut u64) {
    let mut i = len;
    while i > 1 {
        i -= 1;
        let j = random_index(rng, i + 1);
        cards.swap(i as usize, j as usize);
    }
}
