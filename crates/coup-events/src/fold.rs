use crate::error::FoldError;
use crate::event::{CoinLoc, DomainEvent};
use crate::ids::{Card, CardId, PlayerId};
use crate::state::{GameState, Phase};

pub fn fold(events: &[DomainEvent]) -> Result<GameState, FoldError> {
    if events.is_empty() {
        return Err(FoldError::Empty);
    }
    let mut state = GameState::unstarted();
    for event in events {
        state = apply_event(state, event)?;
    }
    Ok(state)
}

pub fn fold_prefixes(events: &[DomainEvent]) -> Result<Vec<GameState>, FoldError> {
    if events.is_empty() {
        return Err(FoldError::Empty);
    }
    let mut state = GameState::unstarted();
    let mut out = Vec::with_capacity(events.len());
    for event in events {
        state = apply_event(state, event)?;
        out.push(state.clone());
    }
    Ok(out)
}

pub fn apply_event(mut state: GameState, event: &DomainEvent) -> Result<GameState, FoldError> {
    match event {
        DomainEvent::GameStarted {
            seed,
            bank,
            treasury,
            players,
            deck,
        } => {
            if state.started {
                return Err(FoldError::DuplicateStart);
            }
            state.started = true;
            state.seed = *seed;
            state.bank = *bank;
            state.treasury = *treasury;
            state.players = players.clone();
            state.deck = deck.clone();
            state.turn = 1;
            state.phase = Phase::Unstarted;
            state.pending = None;
            state.holding.clear();
        }
        DomainEvent::ActionDeclared { actor, action } => {
            require_started(&state)?;
            state.pending = Some(crate::state::PendingAction {
                actor: *actor,
                action: *action,
            });
        }
        DomainEvent::CoinsPaid { player, amount } => {
            move_coins(
                &mut state,
                CoinLoc::Player(*player),
                CoinLoc::Treasury,
                *amount,
            )?;
        }
        DomainEvent::ChallengeOpened { .. }
        | DomainEvent::BlockOpened { .. }
        | DomainEvent::PlayerPassed { .. }
        | DomainEvent::ChallengeDeclared { .. }
        | DomainEvent::BlockDeclared { .. }
        | DomainEvent::ClaimConceded { .. }
        | DomainEvent::ActionCancelled { .. }
        | DomainEvent::ActionResolved { .. } => {
            require_started(&state)?;
        }
        DomainEvent::ClaimProved { claimant, card } => {
            let taken = take_influence(&mut state, *claimant, card.id)?;
            if taken != *card {
                return Err(FoldError::MissingCard(card.id));
            }
            state.deck.push(*card);
        }
        DomainEvent::DeckReplaced { deck } => {
            if !same_multiset(&state.deck, deck) {
                return Err(FoldError::BadShuffle);
            }
            state.deck = deck.clone();
        }
        DomainEvent::CardDrawn { player, card } => {
            let drawn = pop_deck_card(&mut state, card.id)?;
            if drawn != *card {
                return Err(FoldError::MissingCard(card.id));
            }
            player_mut(&mut state, *player)?.influence.push(*card);
        }
        DomainEvent::InfluenceLost { player, card } => {
            let taken = take_influence(&mut state, *player, card.id)?;
            if taken != *card {
                return Err(FoldError::MissingCard(card.id));
            }
            player_mut(&mut state, *player)?.revealed.push(*card);
        }
        DomainEvent::PlayerEliminated {
            player,
            coins_returned,
        } => {
            let p = player_mut(&mut state, *player)?;
            if p.coins != *coins_returned {
                return Err(FoldError::BadCoins {
                    amount: *coins_returned,
                });
            }
            p.eliminated = true;
            p.coins = 0;
            state.treasury =
                state
                    .treasury
                    .checked_add(*coins_returned)
                    .ok_or(FoldError::BadCoins {
                        amount: *coins_returned,
                    })?;
        }
        DomainEvent::CoinsMoved { from, to, amount } => {
            move_coins(&mut state, *from, *to, *amount)?;
        }
        DomainEvent::ExchangeTaken { player, drawn } => {
            let mut pool = {
                let p = player_mut(&mut state, *player)?;
                std::mem::take(&mut p.influence)
            };
            for card in drawn {
                let got = pop_deck_card(&mut state, card.id)?;
                if got != *card {
                    return Err(FoldError::MissingCard(card.id));
                }
                pool.push(*card);
            }
            state.holding = pool;
        }
        DomainEvent::ExchangeResolved {
            player,
            kept,
            returned,
        } => {
            let mut pool = std::mem::take(&mut state.holding);
            let mut kept_cards = Vec::new();
            for card in kept {
                let idx = pool
                    .iter()
                    .position(|c| c.id == card.id)
                    .ok_or(FoldError::BadExchange)?;
                let taken = pool.remove(idx);
                if taken != *card {
                    return Err(FoldError::BadExchange);
                }
                kept_cards.push(taken);
            }
            let mut returned_cards = Vec::new();
            for card in returned {
                let idx = pool
                    .iter()
                    .position(|c| c.id == card.id)
                    .ok_or(FoldError::BadExchange)?;
                let taken = pool.remove(idx);
                if taken != *card {
                    return Err(FoldError::BadExchange);
                }
                returned_cards.push(taken);
            }
            if !pool.is_empty() {
                return Err(FoldError::BadExchange);
            }
            player_mut(&mut state, *player)?.influence = kept_cards;
            state.deck.extend(returned_cards);
        }
        DomainEvent::TurnStarted { turn, actor } => {
            require_started(&state)?;
            state.turn = *turn;
            state.pending = None;
            let _ = actor;
        }
        DomainEvent::GameEnded { winner } => {
            require_started(&state)?;
            state.phase = Phase::GameOver { winner: *winner };
            state.pending = None;
        }
        DomainEvent::PhaseEntered { phase } => {
            require_started(&state)?;
            state.phase = phase.clone();
        }
    }

    if !state.started && !matches!(event, DomainEvent::GameStarted { .. }) {
        return Err(FoldError::MissingStart);
    }
    Ok(state)
}

fn require_started(state: &GameState) -> Result<(), FoldError> {
    if state.started {
        Ok(())
    } else {
        Err(FoldError::MissingStart)
    }
}

fn player_mut(state: &mut GameState, id: PlayerId) -> Result<&mut crate::state::Player, FoldError> {
    state.player_mut(id).ok_or(FoldError::UnknownPlayer(id))
}

fn take_influence(
    state: &mut GameState,
    player: PlayerId,
    card: CardId,
) -> Result<Card, FoldError> {
    let p = player_mut(state, player)?;
    let idx = p
        .influence
        .iter()
        .position(|c| c.id == card)
        .ok_or(FoldError::MissingCard(card))?;
    Ok(p.influence.remove(idx))
}

fn pop_deck_card(state: &mut GameState, card: CardId) -> Result<Card, FoldError> {
    let drawn = state
        .deck
        .first()
        .copied()
        .ok_or(FoldError::MissingCard(card))?;
    if drawn.id != card {
        return Err(FoldError::MissingCard(card));
    }
    state.deck.remove(0);
    Ok(drawn)
}

fn move_coins(
    state: &mut GameState,
    from: CoinLoc,
    to: CoinLoc,
    amount: u16,
) -> Result<(), FoldError> {
    if amount == 0 {
        return Ok(());
    }
    match from {
        CoinLoc::Treasury => {
            if state.treasury < amount {
                return Err(FoldError::BadCoins { amount });
            }
            state.treasury -= amount;
        }
        CoinLoc::Player(id) => {
            let p = player_mut(state, id)?;
            if p.coins < amount {
                return Err(FoldError::BadCoins { amount });
            }
            p.coins -= amount;
        }
    }
    match to {
        CoinLoc::Treasury => {
            state.treasury = state
                .treasury
                .checked_add(amount)
                .ok_or(FoldError::BadCoins { amount })?;
        }
        CoinLoc::Player(id) => {
            let p = player_mut(state, id)?;
            p.coins = p
                .coins
                .checked_add(amount)
                .ok_or(FoldError::BadCoins { amount })?;
        }
    }
    Ok(())
}

fn same_multiset(a: &[Card], b: &[Card]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut left = a.to_vec();
    let mut right = b.to_vec();
    left.sort_by_key(|c| c.id);
    right.sort_by_key(|c| c.id);
    left == right
}
