//! Standard Coup rules invariants.

use crate::engine::legal_moves_work;
use crate::types::*;
use crate::work::Work;

/// Check card, coin, deadlock, and winner invariants on a working state.
pub fn check_work(work: &Work) -> Result<(), InvariantFailure> {
    if !(2..=6).contains(&work.n) {
        return Err(InvariantFailure::BadPlayers);
    }
    if work.actor >= work.n {
        return Err(InvariantFailure::BadPlayers);
    }

    let mut counts = [0u8; ROLE_COUNT];
    let mut total = 0u8;

    let mut tally = |card: u8| -> Result<(), InvariantFailure> {
        if card == 0 {
            return Ok(());
        }
        let role = Role::from_packed(card).ok_or(InvariantFailure::CardMultiset)?;
        counts[role.index()] = counts[role.index()].saturating_add(1);
        total = total.saturating_add(1);
        Ok(())
    };

    for p in 0..work.n as usize {
        tally(work.live[p][0])?;
        tally(work.live[p][1])?;
        tally(work.revealed[p][0])?;
        tally(work.revealed[p][1])?;
        let live_n = (work.live[p][0] != 0) as u8 + (work.live[p][1] != 0) as u8;
        let rev_n = (work.revealed[p][0] != 0) as u8 + (work.revealed[p][1] != 0) as u8;
        if live_n + rev_n != STARTING_INFLUENCE {
            return Err(InvariantFailure::CardCount);
        }
        if work.coins[p] > work.bank {
            return Err(InvariantFailure::NegativeCoins);
        }
    }
    for p in work.n as usize..MAX_PLAYERS {
        if work.coins[p] != 0 || work.live[p] != [0, 0] || work.revealed[p] != [0, 0] {
            return Err(InvariantFailure::BadPlayers);
        }
    }
    if work.court_n > 15 {
        return Err(InvariantFailure::CardCount);
    }
    for i in 0..work.court_n as usize {
        if work.court[i] == 0 {
            return Err(InvariantFailure::CardCount);
        }
        tally(work.court[i])?;
    }
    for i in work.court_n as usize..15 {
        if work.court[i] != 0 {
            return Err(InvariantFailure::CardCount);
        }
    }
    if work.phase == Phase::AwaitExchange {
        if work.exch_n != 2 {
            return Err(InvariantFailure::CardCount);
        }
        tally(work.exch[0])?;
        tally(work.exch[1])?;
    } else if work.exch_n != 0 {
        return Err(InvariantFailure::CardCount);
    }

    if total != CARD_COUNT {
        return Err(InvariantFailure::CardCount);
    }
    for count in counts {
        if count != COPIES_PER_ROLE {
            return Err(InvariantFailure::CardMultiset);
        }
    }

    if work.treasury > work.bank {
        return Err(InvariantFailure::NegativeCoins);
    }
    let mut coin_sum = work.treasury as u16;
    for p in 0..work.n as usize {
        coin_sum += work.coins[p] as u16;
    }
    if coin_sum != work.bank as u16 {
        return Err(InvariantFailure::CoinAccounting);
    }

    let living = work.living_count();
    if work.phase == Phase::GameOver {
        if living != 1 || work.winner >= work.n || !work.is_alive(work.winner) {
            return Err(InvariantFailure::Winner);
        }
        return Ok(());
    }
    if living <= 1 {
        return Err(InvariantFailure::Winner);
    }
    if legal_moves_work(work).is_empty() {
        return Err(InvariantFailure::Deadlock);
    }
    Ok(())
}
