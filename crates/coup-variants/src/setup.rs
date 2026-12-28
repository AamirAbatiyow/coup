use crate::card::{Card, COPIES_PER_ROLE, COURT_SIZE};
use crate::coins::Coins;
use crate::config::{RoomConfig, TwoPlayerSetup};
use crate::error::SetupError;
use crate::ids::{CardId, PlayerId};
use crate::phase::{DraftState, Phase};
use crate::rng::Rng;
use crate::state::{GameState, PlayerState};

pub fn build_deck(config: &RoomConfig) -> Vec<Card> {
    let mut cards = Vec::with_capacity(COURT_SIZE);
    let mut next = 0u8;
    for role in config.court().roles() {
        for _ in 0..COPIES_PER_ROLE {
            cards.push(Card::new(CardId::new(next), *role));
            next = next.saturating_add(1);
        }
    }
    cards
}

pub fn create_game(
    config: RoomConfig,
    player_count: usize,
    start: PlayerId,
    rng: &mut Rng,
) -> Result<GameState, SetupError> {
    config
        .validate_for_player_count(player_count)
        .map_err(SetupError::Config)?;
    if start.index() >= player_count {
        return Err(SetupError::StartingPlayerMissing);
    }
    let mut players = Vec::with_capacity(player_count);
    for index in 0..player_count {
        let id = PlayerId::from_index(index).ok_or(SetupError::PlayerCount)?;
        players.push(PlayerState {
            id,
            coins: Coins::ZERO,
            influences: Vec::new(),
            revealed: Vec::new(),
        });
    }

    let mut paid = Coins::ZERO;
    for (index, player) in players.iter_mut().enumerate() {
        let coins = config
            .coins_for_seat(player_count, index, start.index())
            .map_err(SetupError::Config)?;
        player.coins = coins;
        paid = paid.saturating_add(coins);
    }
    let bank = config.bank();
    let treasury = bank.checked_sub(paid).ok_or(SetupError::BankTooSmall)?;

    let mut deck = build_deck(&config);
    rng.shuffle(&mut deck);

    let use_draft = player_count == 2 && config.two_player_setup() == TwoPlayerSetup::OfficialDraft;
    if use_draft {
        return start_draft(config, players, deck, treasury, bank, start);
    }

    let mut cursor = 0usize;
    for player in &mut players {
        let first = deck.get(cursor).copied().ok_or(SetupError::PlayerCount)?;
        let second = deck
            .get(cursor + 1)
            .copied()
            .ok_or(SetupError::PlayerCount)?;
        player.influences = vec![first, second];
        cursor += 2;
    }
    let remaining = deck.split_off(cursor);

    Ok(GameState {
        config,
        players,
        deck: remaining,
        removed: Vec::new(),
        pending: Vec::new(),
        treasury,
        bank,
        phase: Phase::AwaitAction { actor: start },
        start,
        turn: 1,
    })
}

fn start_draft(
    config: RoomConfig,
    players: Vec<PlayerState>,
    deck: Vec<Card>,
    treasury: Coins,
    bank: Coins,
    start: PlayerId,
) -> Result<GameState, SetupError> {
    let roles = config.court().roles();
    let mut by_role: Vec<Vec<Card>> = roles.iter().map(|_| Vec::new()).collect();
    for card in deck {
        let slot = roles
            .iter()
            .position(|role| *role == card.role)
            .ok_or(SetupError::PlayerCount)?;
        by_role
            .get_mut(slot)
            .ok_or(SetupError::PlayerCount)?
            .push(card);
    }
    let mut sets = vec![Vec::new(), Vec::new(), Vec::new()];
    for copies in by_role {
        if copies.len() != COPIES_PER_ROLE {
            return Err(SetupError::PlayerCount);
        }
        for (set_index, card) in copies.into_iter().enumerate() {
            sets.get_mut(set_index)
                .ok_or(SetupError::PlayerCount)?
                .push(card);
        }
    }
    let third = sets.pop().ok_or(SetupError::PlayerCount)?;
    let player_sets = sets;
    if player_sets.len() != 2 || third.len() != roles.len() {
        return Err(SetupError::PlayerCount);
    }
    for set in &player_sets {
        if set.len() != roles.len() {
            return Err(SetupError::PlayerCount);
        }
        let mut seen = Vec::new();
        for card in set {
            if seen.contains(&card.role) {
                return Err(SetupError::PlayerCount);
            }
            seen.push(card.role);
        }
    }

    Ok(GameState {
        config,
        players,
        deck: Vec::new(),
        removed: Vec::new(),
        pending: Vec::new(),
        treasury,
        bank,
        phase: Phase::Draft(DraftState {
            sets: player_sets,
            third,
            picks: vec![None, None],
            next: start,
        }),
        start,
        turn: 0,
    })
}

pub fn finish_draft(state: &mut GameState, rng: &mut Rng) -> Result<(), SetupError> {
    let Phase::Draft(draft) = &state.phase else {
        return Err(SetupError::PlayerCount);
    };
    if draft.picks.iter().any(Option::is_none) {
        return Err(SetupError::PlayerCount);
    }
    let picks: Vec<Card> = draft.picks.iter().flatten().copied().collect();
    let mut removed = Vec::new();
    for (seat, set) in draft.sets.iter().enumerate() {
        let kept = picks.get(seat).copied().ok_or(SetupError::PlayerCount)?;
        for card in set {
            if card.id != kept.id {
                removed.push(*card);
            }
        }
    }
    let mut third = draft.third.clone();
    rng.shuffle(&mut third);
    let first = third.first().copied().ok_or(SetupError::PlayerCount)?;
    let second = third.get(1).copied().ok_or(SetupError::PlayerCount)?;
    let court = third.split_off(2);

    if let Some(player) = state.players.get_mut(0) {
        player.influences = vec![picks[0], first];
    }
    if let Some(player) = state.players.get_mut(1) {
        player.influences = vec![picks[1], second];
    }
    state.removed = removed;
    state.deck = court;
    state.phase = Phase::AwaitAction { actor: state.start };
    state.turn = 1;
    Ok(())
}
