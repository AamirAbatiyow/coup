pub trait Rng {
    fn next(&mut self) -> f64;
}

#[derive(Clone, Debug)]
pub struct Mulberry32 {
    t: u32,
}

impl Mulberry32 {
    pub fn new(seed: u32) -> Self {
        Self { t: seed }
    }
}

impl Rng for Mulberry32 {
    fn next(&mut self) -> f64 {
        self.t = self.t.wrapping_add(0x6d2b79f5);
        let mut r = (self.t ^ (self.t >> 15)).wrapping_mul(1 | self.t);
        r ^= r.wrapping_add((r ^ (r >> 7)).wrapping_mul(61 | r));
        ((r ^ (r >> 14)) as f64) / 4294967296.0
    }
}

pub fn create_rng(seed: u32) -> Mulberry32 {
    Mulberry32::new(seed)
}

pub fn random_int(rng: &mut dyn Rng, max_exclusive: usize) -> usize {
    assert!(max_exclusive > 0, "maxExclusive must be positive");
    (rng.next() * max_exclusive as f64).floor() as usize
}

pub fn shuffle<T: Clone>(items: &[T], rng: &mut dyn Rng) -> Vec<T> {
    let mut next = items.to_vec();
    for i in (1..next.len()).rev() {
        let j = random_int(rng, i + 1);
        next.swap(i, j);
    }
    next
}

pub fn draw_cards(deck: &[crate::Card], count: usize) -> (Vec<crate::Card>, Vec<crate::Card>) {
    assert!(deck.len() >= count, "deck underflow");
    (deck[..count].to_vec(), deck[count..].to_vec())
}
