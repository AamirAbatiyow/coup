use crate::error::ProtoError;
use crate::model::{Patch, PlayerId, PlayerView, TableView};

/// Build the field patches that turn `prev` into `next` for one viewer.
pub fn diff_views(prev: &TableView, next: &TableView) -> Vec<Patch> {
    let mut patches = Vec::new();
    if prev.players.len() != next.players.len()
        || prev
            .players
            .iter()
            .zip(&next.players)
            .any(|(a, b)| a.id != b.id)
    {
        patches.push(Patch::Players {
            players: next.players.clone(),
        });
    } else {
        for (before, after) in prev.players.iter().zip(&next.players) {
            push_player_patches(&mut patches, before, after);
        }
    }
    if prev.deck_count != next.deck_count {
        patches.push(Patch::DeckCount {
            deck_count: next.deck_count,
        });
    }
    if prev.treasury != next.treasury {
        patches.push(Patch::Treasury {
            treasury: next.treasury,
        });
    }
    if prev.bank != next.bank {
        patches.push(Patch::Bank { bank: next.bank });
    }
    if prev.phase != next.phase {
        patches.push(Patch::Phase {
            phase: next.phase.clone(),
        });
    }
    if prev.actor != next.actor {
        patches.push(Patch::Actor { actor: next.actor });
    }
    if prev.turn != next.turn {
        patches.push(Patch::Turn { turn: next.turn });
    }
    patches
}

fn push_player_patches(patches: &mut Vec<Patch>, before: &PlayerView, after: &PlayerView) {
    if before.coins != after.coins {
        patches.push(Patch::PlayerCoins {
            player: after.id,
            coins: after.coins,
        });
    }
    if before.influences != after.influences {
        patches.push(Patch::PlayerInfluences {
            player: after.id,
            influences: after.influences.clone(),
        });
    }
    if before.revealed != after.revealed {
        patches.push(Patch::PlayerRevealed {
            player: after.id,
            revealed: after.revealed.clone(),
        });
    }
    if before.eliminated != after.eliminated {
        patches.push(Patch::PlayerEliminated {
            player: after.id,
            eliminated: after.eliminated,
        });
    }
}

/// Apply patches in order. The viewer field is left unchanged.
pub fn apply_patches(view: &mut TableView, patches: &[Patch]) -> Result<(), ProtoError> {
    for patch in patches {
        match patch {
            Patch::Players { players } => {
                view.players = players.clone();
            }
            Patch::PlayerCoins { player, coins } => {
                player_mut(view, *player)?.coins = *coins;
            }
            Patch::PlayerInfluences { player, influences } => {
                player_mut(view, *player)?.influences = influences.clone();
            }
            Patch::PlayerRevealed { player, revealed } => {
                player_mut(view, *player)?.revealed = revealed.clone();
            }
            Patch::PlayerEliminated { player, eliminated } => {
                player_mut(view, *player)?.eliminated = *eliminated;
            }
            Patch::DeckCount { deck_count } => view.deck_count = *deck_count,
            Patch::Treasury { treasury } => view.treasury = *treasury,
            Patch::Bank { bank } => view.bank = *bank,
            Patch::Phase { phase } => view.phase = phase.clone(),
            Patch::Actor { actor } => view.actor = *actor,
            Patch::Turn { turn } => view.turn = *turn,
        }
    }
    Ok(())
}

fn player_mut(view: &mut TableView, id: PlayerId) -> Result<&mut PlayerView, ProtoError> {
    view.players
        .iter_mut()
        .find(|player| player.id == id)
        .ok_or(ProtoError::UnknownPlayer(id.0))
}

/// True when every hidden card in `view` omits id and role.
pub fn hidden_cards_are_opaque(view: &TableView) -> bool {
    for player in &view.players {
        if player.id != view.viewer && player.influences.iter().any(|card| !card.is_hidden()) {
            return false;
        }
    }
    if let crate::model::PhaseView::AwaitExchange { actor, drawn, .. } = &view.phase {
        if *actor != view.viewer && drawn.iter().any(|card| !card.is_hidden()) {
            return false;
        }
    }
    true
}
