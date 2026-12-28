use crate::types::Card;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rng {
    state: u32,
}

impl Rng {
    pub fn from_seed(seed: u32) -> Self {
        Self { state: seed }
    }

    pub fn from_state(state: u32) -> Self {
        Self { state }
    }

    pub fn state(&self) -> u32 {
        self.state
    }

    pub fn next_u32(&mut self) -> u32 {
        self.state = self.state.wrapping_add(0x6D2B_79F5);
        let mut t = self.state;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        t ^ (t >> 14)
    }

    pub fn random_int(&mut self, max_exclusive: usize) -> usize {
        if max_exclusive == 0 {
            return 0;
        }
        (self.next_u32() as usize) % max_exclusive
    }
}

pub fn shuffle<T>(items: &mut [T], rng: &mut Rng) {
    for i in (1..items.len()).rev() {
        let j = rng.random_int(i + 1);
        items.swap(i, j);
    }
}

pub fn draw_cards(deck: &[Card], count: usize) -> Result<(Vec<Card>, Vec<Card>), String> {
    if deck.len() < count {
        return Err("deck underflow".to_string());
    }
    Ok((deck[..count].to_vec(), deck[count..].to_vec()))
}
