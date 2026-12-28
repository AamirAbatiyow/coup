//! Deterministic court-shuffle oracle.
//!
//! The published Coup rules say the Court deck is shuffled, without naming a
//! permutation algorithm. Both the reference model and the engine realize
//! "shuffle" with the same mulberry32 + Fisher–Yates oracle as
//! `packages/coup-engine/src/rng.ts`, so differential traces can compare deck
//! order. The oracle is not a rule of Coup.

use crate::types::Card;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rng {
    t: u32,
}

pub fn create_rng(seed: u32) -> Rng {
    Rng { t: seed }
}

impl Rng {
    pub fn next_f64(&mut self) -> f64 {
        self.t = self.t.wrapping_add(0x6d2b79f5);
        let mut r = imul(self.t ^ (self.t >> 15), 1 | self.t);
        r ^= r.wrapping_add(imul(r ^ (r >> 7), 61 | r));
        let bits = r ^ (r >> 14);
        (bits as f64) / 4294967296.0
    }

    pub fn state(&self) -> u32 {
        self.t
    }
}

fn imul(a: u32, b: u32) -> u32 {
    a.wrapping_mul(b)
}

pub fn random_int(rng: &mut Rng, max_exclusive: usize) -> usize {
    assert!(max_exclusive > 0, "maxExclusive must be positive");
    (rng.next_f64() * max_exclusive as f64).floor() as usize
}

pub fn shuffle<T: Clone>(items: &[T], rng: &mut Rng) -> Vec<T> {
    let mut next = items.to_vec();
    if next.len() <= 1 {
        return next;
    }
    for i in (1..next.len()).rev() {
        let j = random_int(rng, i + 1);
        next.swap(i, j);
    }
    next
}

pub fn draw_cards(deck: &[Card], count: usize) -> (Vec<Card>, Vec<Card>) {
    assert!(deck.len() >= count, "deck underflow");
    (deck[..count].to_vec(), deck[count..].to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mulberry32_matches_node_reference() {
        let cases: &[(u32, [f64; 5])] = &[
            (
                0,
                [
                    0.266429208685,
                    0.000329745701,
                    0.223272027448,
                    0.146202147938,
                    0.467327822931,
                ],
            ),
            (
                1,
                [
                    0.627073940588,
                    0.002735721180,
                    0.527447039960,
                    0.981050967472,
                    0.968377898214,
                ],
            ),
            (
                7,
                [
                    0.011704753153,
                    0.061958257575,
                    0.976907632779,
                    0.699028705712,
                    0.521445268532,
                ],
            ),
        ];
        for (seed, expected) in cases {
            let mut rng = create_rng(*seed);
            for value in expected {
                let got = rng.next_f64();
                assert!(
                    (got - value).abs() < 1e-12,
                    "seed {seed}: got {got}, expected {value}"
                );
            }
        }
    }
}
