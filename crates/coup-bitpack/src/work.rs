//! Unpacked working state. Lives on the stack, `Copy`, and is the engine's
//! mutation form. The public [`crate::PackedState`] is the bitpacked image.

use crate::rng::{random_index, shuffle};
use crate::types::*;

/// Stack working state. Size is asserted `< 128` in `lib.rs`.
#[allow(missing_docs)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Work {
    pub n: u8,
    pub current: u8,
    pub phase: Phase,
    pub action: ActionKind,
    pub actor: u8,
    pub target: u8,
    pub claimant: u8,
    pub claim_role: u8,
    pub claim_source: ClaimSource,
    pub challenger: u8,
    pub blocker: u8,
    pub block_role: u8,
    pub pending: u8,
    pub cont: Continuation,
    pub lose_player: u8,
    pub treasury: u8,
    pub bank: u8,
    pub winner: u8,
    pub paid: bool,
    pub coins: [u8; MAX_PLAYERS],
    pub live: [[u8; 2]; MAX_PLAYERS],
    pub revealed: [[u8; 2]; MAX_PLAYERS],
    pub court: [u8; 15],
    pub court_n: u8,
    pub exch: [u8; 4],
    pub exch_n: u8,
    pub rng: u64,
}

impl Work {
    /// Empty table. Call [`Work::deal`] before play.
    pub const fn empty() -> Self {
        Self {
            n: 0,
            current: 0,
            phase: Phase::AwaitAction,
            action: ActionKind::Income,
            actor: 0,
            target: NO_PLAYER,
            claimant: NO_PLAYER,
            claim_role: 0,
            claim_source: ClaimSource::Action,
            challenger: NO_PLAYER,
            blocker: NO_PLAYER,
            block_role: 0,
            pending: 0,
            cont: Continuation::EndTurn,
            lose_player: NO_PLAYER,
            treasury: 0,
            bank: DEFAULT_BANK,
            winner: NO_PLAYER,
            paid: false,
            coins: [0; MAX_PLAYERS],
            live: [[0; 2]; MAX_PLAYERS],
            revealed: [[0; 2]; MAX_PLAYERS],
            court: [0; 15],
            court_n: 0,
            exch: [0; 4],
            exch_n: 0,
            rng: 0,
        }
    }

    /// Deal a new 2-6 player game. Starting player is seat 0.
    pub fn deal(n_players: u8, seed: u64, bank: u8) -> Result<Self, ApplyError> {
        if !(2..=6).contains(&n_players) {
            return Err(ApplyError::InvalidSetup);
        }
        if bank < 12 {
            return Err(ApplyError::InvalidSetup);
        }
        let mut work = Self::empty();
        work.n = n_players;
        work.bank = bank;
        work.rng = crate::rng::seed_state(seed);
        work.actor = 0;
        work.current = 0;
        work.phase = Phase::AwaitAction;

        let mut deck = [0u8; 15];
        let mut i = 0usize;
        for role in Role::ALL {
            for _ in 0..COPIES_PER_ROLE {
                deck[i] = role.packed();
                i += 1;
            }
        }
        shuffle(&mut deck, CARD_COUNT, &mut work.rng);

        let mut cursor = 0usize;
        let mut paid = 0u8;
        for p in 0..n_players {
            work.live[p as usize][0] = deck[cursor];
            work.live[p as usize][1] = deck[cursor + 1];
            cursor += 2;
            let coins = if n_players == 2 && p == 0 { 1 } else { 2 };
            work.coins[p as usize] = coins;
            paid = paid.saturating_add(coins);
        }
        if paid > bank {
            return Err(ApplyError::InvalidSetup);
        }
        work.court_n = CARD_COUNT - n_players * STARTING_INFLUENCE;
        let court_n = work.court_n as usize;
        work.court[..court_n].copy_from_slice(&deck[cursor..cursor + court_n]);
        work.treasury = bank - paid;
        Ok(work)
    }

    #[inline]
    pub fn live_n(&self, player: u8) -> u8 {
        let slots = self.live[player as usize];
        (slots[0] != 0) as u8 + (slots[1] != 0) as u8
    }

    #[inline]
    pub fn rev_n(&self, player: u8) -> u8 {
        let slots = self.revealed[player as usize];
        (slots[0] != 0) as u8 + (slots[1] != 0) as u8
    }

    #[inline]
    pub fn is_alive(&self, player: u8) -> bool {
        player < self.n && self.live_n(player) > 0
    }

    #[inline]
    pub fn living_mask(&self) -> u8 {
        let mut mask = 0u8;
        for p in 0..self.n {
            if self.is_alive(p) {
                mask |= 1 << p;
            }
        }
        mask
    }

    #[inline]
    pub fn living_count(&self) -> u8 {
        self.living_mask().count_ones() as u8
    }

    pub fn next_living(&self, from: u8) -> u8 {
        for step in 1..=self.n {
            let p = (from + step) % self.n;
            if self.is_alive(p) {
                return p;
            }
        }
        from
    }

    pub fn compact_live(&mut self, player: u8) {
        let p = player as usize;
        if self.live[p][0] == 0 && self.live[p][1] != 0 {
            self.live[p][0] = self.live[p][1];
            self.live[p][1] = 0;
        }
    }

    pub fn take_treasury(&mut self, amount: u8) -> u8 {
        let taken = amount.min(self.treasury);
        self.treasury -= taken;
        taken
    }

    pub fn add_coins(&mut self, player: u8, amount: u8) {
        self.coins[player as usize] = self.coins[player as usize].saturating_add(amount);
    }

    pub fn pay_to_treasury(&mut self, player: u8, amount: u8) {
        self.coins[player as usize] -= amount;
        self.treasury = self.treasury.saturating_add(amount);
    }

    pub fn eliminate_if_dead(&mut self, player: u8) {
        if self.live_n(player) > 0 {
            return;
        }
        let coins = self.coins[player as usize];
        if coins == 0 {
            return;
        }
        self.coins[player as usize] = 0;
        self.treasury = self.treasury.saturating_add(coins);
    }

    pub fn reveal_influence(&mut self, player: u8, index: u8) -> Result<(), ApplyError> {
        let p = player as usize;
        let idx = index as usize;
        if idx >= 2 || self.live[p][idx] == 0 {
            return Err(ApplyError::InvalidIndex);
        }
        let card = self.live[p][idx];
        self.live[p][idx] = 0;
        self.compact_live(player);
        if self.revealed[p][0] == 0 {
            self.revealed[p][0] = card;
        } else {
            self.revealed[p][1] = card;
        }
        self.eliminate_if_dead(player);
        Ok(())
    }

    pub fn draw_court(&mut self) -> u8 {
        debug_assert!(self.court_n > 0);
        let card = self.court[0];
        let n = self.court_n as usize;
        for i in 1..n {
            self.court[i - 1] = self.court[i];
        }
        self.court[n - 1] = 0;
        self.court_n -= 1;
        card
    }

    pub fn return_to_court_and_shuffle(&mut self, card: u8) {
        let n = self.court_n as usize;
        self.court[n] = card;
        self.court_n += 1;
        shuffle(&mut self.court, self.court_n, &mut self.rng);
    }

    pub fn give_live(&mut self, player: u8, card: u8) {
        let p = player as usize;
        if self.live[p][0] == 0 {
            self.live[p][0] = card;
        } else {
            self.live[p][1] = card;
        }
    }

    pub fn matching_live(&self, player: u8, role: u8) -> [u8; 2] {
        let mut out = [255u8; 2];
        let mut n = 0usize;
        for i in 0..2 {
            if self.live[player as usize][i] == role {
                out[n] = i as u8;
                n += 1;
            }
        }
        out
    }

    pub fn exchange_pool(&self, player: u8) -> ([u8; 4], u8) {
        let mut pool = [0u8; 4];
        let mut n = 0u8;
        for i in 0..2 {
            let card = self.live[player as usize][i];
            if card != 0 {
                pool[n as usize] = card;
                n += 1;
            }
        }
        for i in 0..self.exch_n {
            pool[n as usize] = self.exch[i as usize];
            n += 1;
        }
        (pool, n)
    }

    pub fn random_living_except(&mut self, except: u8) -> Option<u8> {
        let mut seats = [0u8; MAX_PLAYERS];
        let mut n = 0u8;
        for p in 0..self.n {
            if p != except && self.is_alive(p) {
                seats[n as usize] = p;
                n += 1;
            }
        }
        if n == 0 {
            None
        } else {
            Some(seats[random_index(&mut self.rng, n) as usize])
        }
    }
}

/// Legal block roles for an action, as packed role values. Unused slots are 0.
#[inline]
pub fn legal_block_roles(action: ActionKind) -> [u8; 2] {
    match action {
        ActionKind::ForeignAid => [Role::Duke.packed(), 0],
        ActionKind::Steal => [Role::Captain.packed(), Role::Ambassador.packed()],
        ActionKind::Assassinate => [Role::Contessa.packed(), 0],
        _ => [0, 0],
    }
}
