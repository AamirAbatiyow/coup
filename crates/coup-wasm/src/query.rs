use crate::types::{Card, GameState, PlayerId, PlayerState, TablePhase, TablePlayer, TableView};

pub fn get_player<'a>(state: &'a GameState, id: &PlayerId) -> Option<&'a PlayerState> {
    state.players.iter().find(|player| player.id == *id)
}

pub fn require_player<'a>(state: &'a GameState, id: &PlayerId) -> &'a PlayerState {
    get_player(state, id).expect("player must exist after validation")
}

pub fn replace_player(state: &GameState, next: PlayerState) -> GameState {
    let mut cloned = state.clone();
    for player in &mut cloned.players {
        if player.id == next.id {
            *player = next;
            break;
        }
    }
    cloned
}

pub fn living_players(state: &GameState) -> Vec<&PlayerState> {
    state
        .players
        .iter()
        .filter(|player| player.is_alive())
        .collect()
}

pub fn living_ids(state: &GameState) -> Vec<PlayerId> {
    living_players(state)
        .into_iter()
        .map(|player| player.id.clone())
        .collect()
}

pub fn other_living_ids(state: &GameState, except: &PlayerId) -> Vec<PlayerId> {
    living_ids(state)
        .into_iter()
        .filter(|id| id != except)
        .collect()
}

pub fn next_living_actor(state: &GameState, from: &PlayerId) -> PlayerId {
    let ids: Vec<PlayerId> = state
        .players
        .iter()
        .map(|player| player.id.clone())
        .collect();
    let start = ids.iter().position(|id| id == from).unwrap_or(0);
    for step in 1..=ids.len() {
        let id = &ids[(start + step) % ids.len()];
        if get_player(state, id).is_some_and(|player| player.is_alive()) {
            return id.clone();
        }
    }
    from.clone()
}

pub fn pending_exchange_cards(state: &GameState) -> &[Card] {
    match &state.phase {
        crate::types::Phase::AwaitExchange { drawn, .. } => drawn,
        _ => &[],
    }
}

pub fn collect_all_cards(state: &GameState) -> Vec<Card> {
    let mut cards = Vec::new();
    for player in &state.players {
        cards.extend(player.influences.iter().cloned());
        cards.extend(player.revealed.iter().cloned());
    }
    cards.extend(state.deck.iter().cloned());
    cards.extend(pending_exchange_cards(state).iter().cloned());
    cards
}

pub fn matching_influence_indexes(cards: &[Card], role: crate::types::Role) -> Vec<usize> {
    cards
        .iter()
        .enumerate()
        .filter_map(|(index, card)| (card.role == role).then_some(index))
        .collect()
}

pub fn table_player<'a>(view: &'a TableView, id: &PlayerId) -> Option<&'a TablePlayer> {
    view.players.iter().find(|player| player.id == *id)
}

pub fn table_living_ids(view: &TableView) -> Vec<PlayerId> {
    view.players
        .iter()
        .filter(|player| player.is_alive())
        .map(|player| player.id.clone())
        .collect()
}

pub fn table_other_living_ids(view: &TableView, except: &PlayerId) -> Vec<PlayerId> {
    table_living_ids(view)
        .into_iter()
        .filter(|id| id != except)
        .collect()
}

pub fn view_from_state(state: &GameState) -> TableView {
    TableView {
        players: state
            .players
            .iter()
            .map(|player| TablePlayer {
                id: player.id.clone(),
                coins: player.coins,
                influences: Some(player.influences.clone()),
                influence_count: player.influences.len(),
                revealed: player.revealed.clone(),
            })
            .collect(),
        phase: match &state.phase {
            crate::types::Phase::AwaitAction { actor } => TablePhase::AwaitAction {
                actor: actor.clone(),
            },
            crate::types::Phase::AwaitActionChallenge {
                actor,
                action,
                claimed_role,
                pending,
            } => TablePhase::AwaitActionChallenge {
                actor: actor.clone(),
                action: action.clone(),
                claimed_role: *claimed_role,
                pending: pending.clone(),
            },
            crate::types::Phase::AwaitProve {
                claimant,
                challenger,
                claimed_role,
                source,
                action,
                actor,
            } => TablePhase::AwaitProve {
                claimant: claimant.clone(),
                challenger: challenger.clone(),
                claimed_role: *claimed_role,
                source: *source,
                action: action.clone(),
                actor: actor.clone(),
            },
            crate::types::Phase::AwaitBlock {
                actor,
                action,
                pending,
            } => TablePhase::AwaitBlock {
                actor: actor.clone(),
                action: action.clone(),
                pending: pending.clone(),
            },
            crate::types::Phase::AwaitBlockChallenge {
                actor,
                action,
                blocker,
                claimed_role,
                pending,
            } => TablePhase::AwaitBlockChallenge {
                actor: actor.clone(),
                action: action.clone(),
                blocker: blocker.clone(),
                claimed_role: *claimed_role,
                pending: pending.clone(),
            },
            crate::types::Phase::AwaitLoseInfluence {
                actor,
                player,
                then,
            } => TablePhase::AwaitLoseInfluence {
                actor: actor.clone(),
                player: player.clone(),
                then: then.clone(),
            },
            crate::types::Phase::AwaitExchange { actor, drawn } => TablePhase::AwaitExchange {
                actor: actor.clone(),
                drawn: Some(drawn.clone()),
                drawn_count: drawn.len(),
            },
            crate::types::Phase::GameOver { winner } => TablePhase::GameOver {
                winner: winner.clone(),
            },
        },
        actor: state.actor.clone(),
    }
}
