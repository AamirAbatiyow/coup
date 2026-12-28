use rand::Rng;

use crate::types::{
    all_roles_deck, Action, AfterReveal, Card, Claim, Command, CommandBuf, EngineError, GameState,
    Phase, Player, PlayerId, Role, BANK_TOTAL, DECK_SIZE, MAX_PLAYERS,
};

pub fn new_game<R: Rng>(player_count: u8, rng: &mut R) -> Result<GameState, EngineError> {
    let mut deck = all_roles_deck();
    shuffle(&mut deck, rng);
    deal(player_count, deck)
}

pub fn new_game_ordered(
    player_count: u8,
    roles: [Role; DECK_SIZE],
) -> Result<GameState, EngineError> {
    let mut counts = [0u8; 5];
    let mut deck = all_roles_deck();
    for (i, role) in roles.iter().copied().enumerate() {
        counts[role.index()] += 1;
        deck[i].role = role;
        deck[i].revealed = false;
    }
    if counts.iter().any(|count| *count != 3) {
        return Err(EngineError::InvalidDeck);
    }
    deal(player_count, deck)
}

pub fn apply<R: Rng>(
    state: &GameState,
    actor: PlayerId,
    command: Command,
    rng: &mut R,
) -> Result<GameState, EngineError> {
    if actor.index() >= state.player_count as usize {
        return Err(EngineError::InvalidPlayer);
    }
    if matches!(state.phase, Phase::GameOver { .. }) {
        return Err(EngineError::GameAlreadyOver);
    }
    if !state.players[actor.index()].alive()
        && !matches!(state.phase, Phase::AwaitReveal { player, .. } if player == actor)
    {
        return Err(EngineError::PlayerEliminated);
    }

    let mut next = *state;
    match next.phase {
        Phase::AwaitAction => apply_action(&mut next, actor, command)?,
        Phase::AwaitChallenge { claim, pending } => {
            apply_challenge_window(&mut next, actor, command, claim, pending)?
        }
        Phase::AwaitProve { claim, challenger } => {
            apply_prove(&mut next, actor, command, claim, challenger, rng)?
        }
        Phase::AwaitBlock { pending } => apply_block_window(&mut next, actor, command, pending)?,
        Phase::AwaitReveal {
            player,
            next: after,
        } => apply_reveal(&mut next, actor, command, player, after, rng)?,
        Phase::AwaitExchange { drawn } => apply_exchange(&mut next, actor, command, drawn)?,
        Phase::GameOver { .. } => return Err(EngineError::GameAlreadyOver),
    }
    finish_if_won(&mut next);
    Ok(next)
}

pub fn legal_commands(state: &GameState, player: PlayerId) -> CommandBuf {
    let mut out = CommandBuf::new();
    if player.index() >= state.player_count as usize {
        return out;
    }
    match state.phase {
        Phase::GameOver { .. } => {}
        Phase::AwaitAction => {
            if player != state.current || !state.players[player.index()].alive() {
                return out;
            }
            fill_actions(state, player, &mut out);
        }
        Phase::AwaitChallenge { pending, .. } | Phase::AwaitBlock { pending } => {
            if pending & player.bit() == 0 {
                return out;
            }
            out.push(Command::Pass);
            if matches!(state.phase, Phase::AwaitChallenge { .. }) {
                out.push(Command::Challenge);
            } else if let Some(action) = state.pending_action {
                fill_blocks(action, &mut out);
            }
        }
        Phase::AwaitProve { claim, .. } => {
            if player != claim.claimant() {
                return out;
            }
            out.push(Command::Concede);
            let role = claim.role();
            for slot in 0..2u8 {
                if state.players[player.index()].hidden_role(slot) == Some(role) {
                    out.push(Command::Prove { slot });
                }
            }
        }
        Phase::AwaitReveal { player: who, .. } => {
            if player != who {
                return out;
            }
            for slot in 0..2u8 {
                if state.players[player.index()].hidden_role(slot).is_some() {
                    out.push(Command::Reveal { slot });
                }
            }
        }
        Phase::AwaitExchange { .. } => {
            if player != state.current {
                return out;
            }
            let held = state.players[player.index()].hidden_count() + 2;
            for first in 0..held {
                for second in (first + 1)..held {
                    out.push(Command::ExchangeReturn { first, second });
                }
            }
        }
    }
    out
}

pub fn winner(state: &GameState) -> Option<PlayerId> {
    match state.phase {
        Phase::GameOver { winner } => Some(winner),
        _ => None,
    }
}

pub fn check_invariants(state: &GameState) -> Result<(), EngineError> {
    if !(2..=6).contains(&state.player_count) {
        return Err(EngineError::InvariantBroken);
    }
    let mut seen = [false; DECK_SIZE];
    let mut roles = [0u8; 5];
    let mut cards = 0u8;
    let mut coins = state.treasury as u16;

    let mut visit = |card: Card| -> Result<(), EngineError> {
        let id = card.id.get() as usize;
        if id >= DECK_SIZE || seen[id] {
            return Err(EngineError::InvariantBroken);
        }
        seen[id] = true;
        roles[card.role.index()] += 1;
        cards += 1;
        Ok(())
    };

    for i in 0..state.deck_len as usize {
        visit(state.deck[i])?;
    }
    if state.deck[state.deck_len as usize..]
        .iter()
        .any(|card| card.revealed)
    {
        return Err(EngineError::InvariantBroken);
    }

    for i in 0..state.player_count as usize {
        let player = state.players[i];
        coins += player.coins as u16;
        for card in player.cards.into_iter().flatten() {
            visit(card)?;
        }
        if !player.alive() && player.coins != 0 {
            return Err(EngineError::InvariantBroken);
        }
    }

    if let Phase::AwaitExchange { drawn } = state.phase {
        visit(drawn[0])?;
        visit(drawn[1])?;
        if drawn[0].revealed || drawn[1].revealed {
            return Err(EngineError::InvariantBroken);
        }
    }

    if cards != DECK_SIZE as u8 || seen.iter().any(|flag| !*flag) {
        return Err(EngineError::InvariantBroken);
    }
    if roles.iter().any(|count| *count != 3) {
        return Err(EngineError::InvariantBroken);
    }
    if coins != BANK_TOTAL as u16 {
        return Err(EngineError::InvariantBroken);
    }

    let living = living_count(state);
    match state.phase {
        Phase::GameOver { winner } => {
            if living != 1 || !state.players[winner.index()].alive() {
                return Err(EngineError::InvariantBroken);
            }
        }
        _ => {
            if living < 2 {
                return Err(EngineError::InvariantBroken);
            }
            if state.current.index() >= state.player_count as usize
                || !state.players[state.current.index()].alive()
            {
                return Err(EngineError::InvariantBroken);
            }
            let mut any = false;
            for i in 0..state.player_count {
                if !legal_commands(state, PlayerId::from_index(i)).is_empty() {
                    any = true;
                    break;
                }
            }
            if !any {
                return Err(EngineError::InvariantBroken);
            }
        }
    }
    Ok(())
}

fn deal(player_count: u8, deck: [Card; DECK_SIZE]) -> Result<GameState, EngineError> {
    if !(2..=MAX_PLAYERS as u8).contains(&player_count) {
        return Err(EngineError::InvalidPlayerCount);
    }
    let mut players = [Player::EMPTY; MAX_PLAYERS];
    let mut cursor = 0usize;
    for player in players.iter_mut().take(player_count as usize) {
        player.cards[0] = Some(deck[cursor]);
        player.cards[1] = Some(deck[cursor + 1]);
        cursor += 2;
    }
    let mut rest = [deck[0]; DECK_SIZE];
    let deck_len = (DECK_SIZE - cursor) as u8;
    rest[..deck_len as usize].copy_from_slice(&deck[cursor..]);

    let mut treasury = BANK_TOTAL;
    for (i, player) in players.iter_mut().take(player_count as usize).enumerate() {
        player.coins = if player_count == 2 && i == 0 { 1 } else { 2 };
        treasury -= player.coins;
    }

    Ok(GameState {
        player_count,
        players,
        deck: rest,
        deck_len,
        treasury,
        current: PlayerId::from_index(0),
        pending_action: None,
        assassinate_paid: false,
        phase: Phase::AwaitAction,
    })
}

fn apply_action(
    state: &mut GameState,
    actor: PlayerId,
    command: Command,
) -> Result<(), EngineError> {
    if actor != state.current {
        return Err(EngineError::NotYourTurn);
    }
    let Command::Act(action) = command else {
        return Err(EngineError::WrongPhase);
    };
    let coins = state.players[actor.index()].coins;
    if coins >= 10 && !matches!(action, Action::Coup { .. }) {
        return Err(EngineError::MustCoup);
    }
    match action {
        Action::Income => {
            take_from_treasury(state, actor, 1);
            advance_turn(state);
        }
        Action::ForeignAid => {
            state.pending_action = Some(action);
            state.phase = Phase::AwaitBlock {
                pending: living_except(state, actor),
            };
        }
        Action::Coup { target } => {
            require_target(state, actor, target)?;
            if coins < 7 {
                return Err(EngineError::InsufficientCoins);
            }
            pay_treasury(state, actor, 7);
            state.pending_action = Some(action);
            lose_influence(state, target, AfterReveal::NextTurn);
        }
        Action::Tax | Action::Exchange => {
            open_action_challenge(state, actor, action, action.claimed_role().unwrap());
        }
        Action::Assassinate { target } => {
            require_target(state, actor, target)?;
            if coins < 3 {
                return Err(EngineError::InsufficientCoins);
            }
            pay_treasury(state, actor, 3);
            state.assassinate_paid = true;
            open_action_challenge(state, actor, action, Role::Assassin);
        }
        Action::Steal { target } => {
            require_target(state, actor, target)?;
            open_action_challenge(state, actor, action, Role::Captain);
        }
    }
    Ok(())
}

fn apply_challenge_window(
    state: &mut GameState,
    actor: PlayerId,
    command: Command,
    claim: Claim,
    pending: u8,
) -> Result<(), EngineError> {
    if pending & actor.bit() == 0 {
        return Err(
            if living_except(state, claim.claimant()) & actor.bit() == 0 {
                EngineError::NotEligible
            } else {
                EngineError::AlreadyResponded
            },
        );
    }
    match command {
        Command::Pass => {
            let pending = pending & !actor.bit();
            if pending == 0 {
                match claim {
                    Claim::Action { .. } => after_action_challenge_window(state),
                    Claim::Block { .. } => succeed_block(state),
                }
            } else {
                state.phase = Phase::AwaitChallenge { claim, pending };
            }
            Ok(())
        }
        Command::Challenge => {
            state.phase = Phase::AwaitProve {
                claim,
                challenger: actor,
            };
            Ok(())
        }
        _ => Err(EngineError::WrongPhase),
    }
}

fn apply_prove<R: Rng>(
    state: &mut GameState,
    actor: PlayerId,
    command: Command,
    claim: Claim,
    challenger: PlayerId,
    rng: &mut R,
) -> Result<(), EngineError> {
    if actor != claim.claimant() {
        return Err(EngineError::NotYourTurn);
    }
    match command {
        Command::Concede => {
            let next = match claim {
                Claim::Action { .. } => {
                    if state.assassinate_paid {
                        refund_assassinate(state);
                    }
                    AfterReveal::ActionFailedRefund
                }
                Claim::Block { .. } => AfterReveal::AfterBlockFailed,
            };
            lose_influence(state, actor, next);
            Ok(())
        }
        Command::Prove { slot } => {
            let role = claim.role();
            if state.players[actor.index()].hidden_role(slot) != Some(role) {
                return Err(EngineError::CannotProve);
            }
            replace_proven_card(state, actor, slot, rng);
            let next = match claim {
                Claim::Action { .. } => AfterReveal::AfterActionProven,
                Claim::Block { .. } => AfterReveal::BlockSucceeded,
            };
            lose_influence(state, challenger, next);
            Ok(())
        }
        _ => Err(EngineError::WrongPhase),
    }
}

fn apply_block_window(
    state: &mut GameState,
    actor: PlayerId,
    command: Command,
    pending: u8,
) -> Result<(), EngineError> {
    if pending & actor.bit() == 0 {
        return Err(EngineError::NotEligible);
    }
    let action = state.pending_action.ok_or(EngineError::WrongPhase)?;
    match command {
        Command::Pass => {
            let pending = pending & !actor.bit();
            if pending == 0 {
                resolve_action(state);
            } else {
                state.phase = Phase::AwaitBlock { pending };
            }
            Ok(())
        }
        Command::Block(role) => {
            if !block_role_legal(action, role) {
                return Err(EngineError::IllegalBlock);
            }
            if matches!(action, Action::Steal { .. } | Action::Assassinate { .. })
                && action.target() != Some(actor)
            {
                return Err(EngineError::NotEligible);
            }
            let claim = Claim::Block {
                actor: state.current,
                action,
                blocker: actor,
                role,
            };
            state.phase = Phase::AwaitChallenge {
                claim,
                pending: living_except(state, actor),
            };
            Ok(())
        }
        _ => Err(EngineError::WrongPhase),
    }
}

fn apply_reveal<R: Rng>(
    state: &mut GameState,
    actor: PlayerId,
    command: Command,
    player: PlayerId,
    next: AfterReveal,
    _rng: &mut R,
) -> Result<(), EngineError> {
    if actor != player {
        return Err(EngineError::NotYourTurn);
    }
    let Command::Reveal { slot } = command else {
        return Err(EngineError::WrongPhase);
    };
    reveal_slot(state, player, slot)?;
    continue_after_reveal(state, next);
    Ok(())
}

fn apply_exchange(
    state: &mut GameState,
    actor: PlayerId,
    command: Command,
    drawn: [Card; 2],
) -> Result<(), EngineError> {
    if actor != state.current {
        return Err(EngineError::NotYourTurn);
    }
    let Command::ExchangeReturn { first, second } = command else {
        return Err(EngineError::WrongPhase);
    };
    let mut held = [drawn[0]; 4];
    let mut held_len = 0usize;
    for card in state.players[actor.index()].cards.into_iter().flatten() {
        if !card.revealed {
            held[held_len] = card;
            held_len += 1;
        }
    }
    held[held_len] = drawn[0];
    held[held_len + 1] = drawn[1];
    held_len += 2;
    if first == second || first as usize >= held_len || second as usize >= held_len {
        return Err(EngineError::InvalidExchange);
    }

    let mut keep = [drawn[0]; 2];
    let mut keep_len = 0usize;
    for (i, card) in held.iter().copied().enumerate().take(held_len) {
        if i == first as usize || i == second as usize {
            push_deck(state, card);
        } else {
            keep[keep_len] = card;
            keep_len += 1;
        }
    }

    let mut placed = 0usize;
    for slot in state.players[actor.index()].cards.iter_mut() {
        if matches!(slot, Some(card) if !card.revealed) {
            *slot = Some(keep[placed]);
            placed += 1;
        }
    }
    state.pending_action = None;
    advance_turn(state);
    Ok(())
}

fn fill_actions(state: &GameState, player: PlayerId, out: &mut CommandBuf) {
    let coins = state.players[player.index()].coins;
    if coins >= 10 {
        push_targeted(state, player, out, |target| Action::Coup { target });
        return;
    }
    out.push(Command::Act(Action::Income));
    out.push(Command::Act(Action::ForeignAid));
    out.push(Command::Act(Action::Tax));
    out.push(Command::Act(Action::Exchange));
    if coins >= 7 {
        push_targeted(state, player, out, |target| Action::Coup { target });
    }
    if coins >= 3 {
        push_targeted(state, player, out, |target| Action::Assassinate { target });
    }
    push_targeted(state, player, out, |target| Action::Steal { target });
}

fn fill_blocks(action: Action, out: &mut CommandBuf) {
    match action {
        Action::ForeignAid => out.push(Command::Block(Role::Duke)),
        Action::Assassinate { .. } => out.push(Command::Block(Role::Contessa)),
        Action::Steal { .. } => {
            out.push(Command::Block(Role::Captain));
            out.push(Command::Block(Role::Ambassador));
        }
        _ => {}
    }
}

fn push_targeted(
    state: &GameState,
    actor: PlayerId,
    out: &mut CommandBuf,
    make: impl Fn(PlayerId) -> Action,
) {
    for i in 0..state.player_count {
        let target = PlayerId::from_index(i);
        if target != actor && state.players[target.index()].alive() {
            out.push(Command::Act(make(target)));
        }
    }
}

fn open_action_challenge(state: &mut GameState, actor: PlayerId, action: Action, role: Role) {
    state.pending_action = Some(action);
    state.phase = Phase::AwaitChallenge {
        claim: Claim::Action {
            actor,
            action,
            role,
        },
        pending: living_except(state, actor),
    };
}

fn after_action_challenge_window(state: &mut GameState) {
    let action = state.pending_action.expect("action challenge needs action");
    if action.can_be_blocked() {
        open_block_window(state, action);
    } else {
        resolve_action(state);
    }
}

fn open_block_window(state: &mut GameState, action: Action) {
    let pending = match action {
        Action::ForeignAid => living_except(state, state.current),
        Action::Steal { target } | Action::Assassinate { target } => {
            if state.players[target.index()].alive() {
                target.bit()
            } else {
                0
            }
        }
        _ => 0,
    };
    if pending == 0 {
        if matches!(action, Action::Assassinate { .. } | Action::Steal { .. }) {
            state.pending_action = None;
            state.assassinate_paid = false;
            advance_turn(state);
        } else {
            resolve_action(state);
        }
    } else {
        state.phase = Phase::AwaitBlock { pending };
    }
}

fn succeed_block(state: &mut GameState) {
    state.pending_action = None;
    state.assassinate_paid = false;
    advance_turn(state);
}

fn continue_after_reveal(state: &mut GameState, next: AfterReveal) {
    if living_count(state) <= 1 {
        finish_if_won(state);
        return;
    }
    match next {
        AfterReveal::NextTurn => {
            state.pending_action = None;
            state.assassinate_paid = false;
            advance_turn(state);
        }
        AfterReveal::ActionFailedRefund => {
            state.pending_action = None;
            advance_turn(state);
        }
        AfterReveal::AfterActionProven => after_action_challenge_window(state),
        AfterReveal::BlockSucceeded => succeed_block(state),
        AfterReveal::AfterBlockFailed => resolve_action(state),
    }
}

fn resolve_action(state: &mut GameState) {
    let action = state.pending_action.expect("resolve needs action");
    match action {
        Action::ForeignAid => {
            take_from_treasury(state, state.current, 2);
            state.pending_action = None;
            advance_turn(state);
        }
        Action::Tax => {
            take_from_treasury(state, state.current, 3);
            state.pending_action = None;
            advance_turn(state);
        }
        Action::Steal { target } => {
            if state.players[target.index()].alive() {
                let amount = state.players[target.index()].coins.min(2);
                state.players[target.index()].coins -= amount;
                state.players[state.current.index()].coins += amount;
            }
            state.pending_action = None;
            advance_turn(state);
        }
        Action::Assassinate { target } => {
            state.assassinate_paid = false;
            if state.players[target.index()].alive() {
                lose_influence(state, target, AfterReveal::NextTurn);
            } else {
                state.pending_action = None;
                advance_turn(state);
            }
        }
        Action::Exchange => {
            let a = draw(state);
            let b = draw(state);
            state.phase = Phase::AwaitExchange { drawn: [a, b] };
        }
        Action::Income | Action::Coup { .. } => {
            state.pending_action = None;
            advance_turn(state);
        }
    }
}

fn lose_influence(state: &mut GameState, player: PlayerId, next: AfterReveal) {
    let hidden = hidden_slots(state, player);
    match hidden.1 {
        0 => continue_after_reveal(state, next),
        1 => {
            let _ = reveal_slot(state, player, hidden.0[0]);
            continue_after_reveal(state, next);
        }
        _ => {
            state.phase = Phase::AwaitReveal { player, next };
        }
    }
}

fn reveal_slot(state: &mut GameState, player: PlayerId, slot: u8) -> Result<(), EngineError> {
    let card = state.players[player.index()]
        .cards
        .get_mut(slot as usize)
        .and_then(|entry| entry.as_mut())
        .ok_or(EngineError::InvalidSlot)?;
    if card.revealed {
        return Err(EngineError::InvalidSlot);
    }
    card.revealed = true;
    if !state.players[player.index()].alive() {
        state.treasury += state.players[player.index()].coins;
        state.players[player.index()].coins = 0;
    }
    Ok(())
}

fn replace_proven_card<R: Rng>(state: &mut GameState, player: PlayerId, slot: u8, rng: &mut R) {
    let card = state.players[player.index()].cards[slot as usize]
        .take()
        .expect("prove slot holds a card");
    push_deck(
        state,
        Card {
            revealed: false,
            ..card
        },
    );
    shuffle_deck(state, rng);
    let drawn = draw(state);
    state.players[player.index()].cards[slot as usize] = Some(drawn);
}

fn hidden_slots(state: &GameState, player: PlayerId) -> ([u8; 2], u8) {
    let mut slots = [0u8; 2];
    let mut len = 0u8;
    for slot in 0..2u8 {
        if state.players[player.index()].hidden_role(slot).is_some() {
            slots[len as usize] = slot;
            len += 1;
        }
    }
    (slots, len)
}

fn require_target(state: &GameState, actor: PlayerId, target: PlayerId) -> Result<(), EngineError> {
    if target.index() >= state.player_count as usize {
        return Err(EngineError::InvalidTarget);
    }
    if target == actor || !state.players[target.index()].alive() {
        return Err(EngineError::InvalidTarget);
    }
    Ok(())
}

fn block_role_legal(action: Action, role: Role) -> bool {
    match action {
        Action::ForeignAid => role == Role::Duke,
        Action::Assassinate { .. } => role == Role::Contessa,
        Action::Steal { .. } => role == Role::Captain || role == Role::Ambassador,
        _ => false,
    }
}

fn take_from_treasury(state: &mut GameState, player: PlayerId, want: u8) {
    let got = state.treasury.min(want);
    state.treasury -= got;
    state.players[player.index()].coins += got;
}

fn pay_treasury(state: &mut GameState, player: PlayerId, amount: u8) {
    state.players[player.index()].coins -= amount;
    state.treasury += amount;
}

fn refund_assassinate(state: &mut GameState) {
    let actor = state.current;
    let refund = 3.min(state.treasury);
    state.treasury -= refund;
    state.players[actor.index()].coins += refund;
    state.assassinate_paid = false;
}

fn draw(state: &mut GameState) -> Card {
    state.deck_len -= 1;
    state.deck[state.deck_len as usize]
}

fn push_deck(state: &mut GameState, card: Card) {
    state.deck[state.deck_len as usize] = card;
    state.deck_len += 1;
}

fn shuffle<R: Rng>(cards: &mut [Card], rng: &mut R) {
    for i in (1..cards.len()).rev() {
        let j = rng.gen_range(0..=i);
        cards.swap(i, j);
    }
}

fn shuffle_deck<R: Rng>(state: &mut GameState, rng: &mut R) {
    let len = state.deck_len as usize;
    shuffle(&mut state.deck[..len], rng);
}

fn living_except(state: &GameState, except: PlayerId) -> u8 {
    let mut mask = 0u8;
    for i in 0..state.player_count {
        let id = PlayerId::from_index(i);
        if id != except && state.players[id.index()].alive() {
            mask |= id.bit();
        }
    }
    mask
}

fn living_count(state: &GameState) -> u8 {
    (0..state.player_count)
        .filter(|i| state.players[*i as usize].alive())
        .count() as u8
}

fn advance_turn(state: &mut GameState) {
    if finish_if_won(state) {
        return;
    }
    let mut next = state.current.get();
    for _ in 0..state.player_count {
        next = (next + 1) % state.player_count;
        if state.players[next as usize].alive() {
            state.current = PlayerId::from_index(next);
            state.phase = Phase::AwaitAction;
            state.pending_action = None;
            state.assassinate_paid = false;
            return;
        }
    }
}

fn finish_if_won(state: &mut GameState) -> bool {
    if living_count(state) == 1 {
        for i in 0..state.player_count {
            if state.players[i as usize].alive() {
                state.phase = Phase::GameOver {
                    winner: PlayerId::from_index(i),
                };
                state.pending_action = None;
                return true;
            }
        }
    }
    false
}
