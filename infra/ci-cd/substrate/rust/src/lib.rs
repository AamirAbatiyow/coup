//! Deterministic helpers used by the CI substrate binary and tests.

/// Stable banner printed by the gate binary.
pub fn banner() -> &'static str {
    "coup-ci-gate"
}

/// Mix bytes into a 64-bit checksum. Used by tests and the bench workload.
pub fn mix64(seed: u64, rounds: u32) -> u64 {
    let mut x = seed;
    let mut i = 0u32;
    while i < rounds {
        x = x
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(u64::from(i) + 1);
        x ^= x >> 33;
        i += 1;
    }
    x
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn banner_is_stable() {
        assert_eq!(banner(), "coup-ci-gate");
    }

    #[test]
    fn mix64_is_deterministic() {
        assert_eq!(mix64(1, 128), mix64(1, 128));
        assert_ne!(mix64(1, 128), mix64(2, 128));
    }
}
