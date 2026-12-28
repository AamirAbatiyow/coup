//! Zero-allocation bitpacked Coup engine for 2-6 players.
//!
//! [`PackedState`] is a `Copy` image of a complete game. Transitions unpack to a
//! stack [`work::Work`], apply rules, and pack back. No heap allocation occurs
//! on the transition path.

#![deny(unsafe_op_in_unsafe_fn)]
#![allow(missing_docs)]

mod engine;
mod invariants;
mod pack;
mod rng;
mod rollout;
mod types;
mod work;

pub use pack::{packed_bit_count, PACK_WORDS};
pub use rollout::{play_fast, play_packed, play_work, DEFAULT_STEP_CAP};
pub use types::*;
pub use work::Work;

use engine::{apply_work, legal_moves_work};
use invariants::check_work;
use pack::{pack_work, unpack_work};

const _: () = assert!(core::mem::size_of::<PackedState>() < 128);
const _: () = assert!(core::mem::size_of::<Work>() < 128);
const _: () = assert!(core::mem::size_of::<MoveList>() < 512);

/// Complete 2-6 player Coup state packed into 48 bytes.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PackedState {
    words: [u64; PACK_WORDS],
}

impl PackedState {
    /// Deal a new game. Seat 0 starts. Two-player games use the published
    /// starting-coin rule: starter 1 coin, opponent 2 coins.
    pub fn new_game(n_players: u8, seed: u64) -> Result<Self, ApplyError> {
        Self::new_game_with_bank(n_players, seed, DEFAULT_BANK)
    }

    /// Deal a new game with an explicit bank. Bank must fit in the 6-bit coin fields.
    pub fn new_game_with_bank(n_players: u8, seed: u64, bank: u8) -> Result<Self, ApplyError> {
        if bank > 63 {
            return Err(ApplyError::InvalidSetup);
        }
        let work = Work::deal(n_players, seed, bank)?;
        Ok(Self::from_work(&work))
    }

    /// Pack a working state.
    pub fn from_work(work: &Work) -> Self {
        Self {
            words: pack_work(work),
        }
    }

    /// Unpack into a working state.
    pub fn to_work(self) -> Result<Work, InvariantFailure> {
        unpack_work(&self.words).ok_or(InvariantFailure::CorruptPacking)
    }

    /// Raw packed words.
    #[inline]
    pub const fn words(self) -> [u64; PACK_WORDS] {
        self.words
    }

    /// Rebuild from raw words.
    pub fn from_words(words: [u64; PACK_WORDS]) -> Result<Self, InvariantFailure> {
        let state = Self { words };
        state.to_work()?;
        Ok(state)
    }

    /// Current phase.
    pub fn phase(self) -> Phase {
        self.to_work().map(|w| w.phase).unwrap_or(Phase::GameOver)
    }

    /// Whether the game has a winner.
    pub fn is_over(self) -> bool {
        self.phase() == Phase::GameOver
    }

    /// Winning seat, if the game is over.
    pub fn winner(self) -> Option<u8> {
        self.to_work().ok().and_then(|w| {
            if w.phase == Phase::GameOver && w.winner < w.n {
                Some(w.winner)
            } else {
                None
            }
        })
    }

    /// Player count.
    pub fn n_players(self) -> u8 {
        self.to_work().map(|w| w.n).unwrap_or(0)
    }

    /// Seat whose command is expected. For multi-responder windows this is the
    /// lowest pending seat; any pending seat may still act.
    pub fn current_player(self) -> Option<u8> {
        self.to_work().ok().and_then(|w| {
            if w.phase == Phase::GameOver {
                None
            } else {
                Some(w.current)
            }
        })
    }

    /// Legal moves for the current phase. Stack allocated.
    pub fn legal_moves(self) -> MoveList {
        match self.to_work() {
            Ok(work) => legal_moves_work(&work),
            Err(_) => MoveList::new(),
        }
    }

    /// Apply a command. The original state is unchanged on error because `self` is `Copy`.
    pub fn apply(self, mv: Move) -> Result<Self, ApplyError> {
        let mut work = self.to_work().map_err(|_| ApplyError::InvalidSetup)?;
        apply_work(&mut work, mv)?;
        Ok(Self::from_work(&work))
    }

    /// Check standard rules invariants.
    pub fn check_invariants(self) -> Result<(), InvariantFailure> {
        let work = self.to_work()?;
        check_work(&work)
    }

    /// Coin count for a seat.
    pub fn coins(self, player: u8) -> Option<u8> {
        let work = self.to_work().ok()?;
        if player < work.n {
            Some(work.coins[player as usize])
        } else {
            None
        }
    }

    /// Live influence roles for a seat. Empty slots are `None`.
    pub fn live_roles(self, player: u8) -> Option<[Option<Role>; 2]> {
        let work = self.to_work().ok()?;
        if player >= work.n {
            return None;
        }
        Some([
            Role::from_packed(work.live[player as usize][0]),
            Role::from_packed(work.live[player as usize][1]),
        ])
    }

    /// Face-up roles for a seat.
    pub fn revealed_roles(self, player: u8) -> Option<[Option<Role>; 2]> {
        let work = self.to_work().ok()?;
        if player >= work.n {
            return None;
        }
        Some([
            Role::from_packed(work.revealed[player as usize][0]),
            Role::from_packed(work.revealed[player as usize][1]),
        ])
    }

    /// Treasury coins.
    pub fn treasury(self) -> u8 {
        self.to_work().map(|w| w.treasury).unwrap_or(0)
    }

    /// Court deck size.
    pub fn court_len(self) -> u8 {
        self.to_work().map(|w| w.court_n).unwrap_or(0)
    }
}

/// Size of [`PackedState`] in bytes.
pub const fn packed_state_size() -> usize {
    core::mem::size_of::<PackedState>()
}

/// Size of the unpacked working state in bytes.
pub const fn work_state_size() -> usize {
    core::mem::size_of::<Work>()
}
