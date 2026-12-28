use crate::engine::{legal_commands, phase_label, waiting_on, Game, Phase};
use crate::protocol::{PublicCard, SeatRole, SnapshotPlayer, TableSnapshot, YouView};

#[derive(Clone, Debug)]
pub struct SeatInfo {
    pub id: String,
    pub name: String,
    pub connected: bool,
    pub bot: bool,
}

pub struct ViewRequest<'a> {
    pub room_code: &'a str,
    pub host_id: &'a str,
    pub started: bool,
    pub seats: &'a [SeatInfo],
    pub game: Option<&'a Game>,
    pub log: &'a [String],
    pub viewer_id: Option<&'a str>,
    pub role: SeatRole,
}

pub fn project(request: ViewRequest<'_>) -> TableSnapshot {
    let ViewRequest {
        room_code,
        host_id,
        started,
        seats,
        game,
        log,
        viewer_id,
        role,
    } = request;
    let names = |id: &str| {
        seats
            .iter()
            .find(|seat| seat.id == id)
            .map(|seat| seat.name.clone())
            .unwrap_or_else(|| id.to_string())
    };
    let players = seats
        .iter()
        .map(|seat| {
            let seated =
                game.and_then(|game| game.players.iter().find(|player| player.id == seat.id));
            SnapshotPlayer {
                id: seat.id.clone(),
                name: seat.name.clone(),
                coins: seated.map(|player| player.coins).unwrap_or(0),
                influence_count: seated.map(|player| player.influences.len()).unwrap_or(0),
                revealed: seated
                    .map(|player| {
                        player
                            .revealed
                            .iter()
                            .map(|card| PublicCard {
                                id: card.id.clone(),
                                role: card.role,
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
                alive: seated.map(|player| player.alive()).unwrap_or(true),
                connected: seat.connected,
                host: seat.id == host_id,
                bot: seat.bot,
            }
        })
        .collect();

    let you = match (role, viewer_id) {
        (SeatRole::Spectator, Some(id)) => Some(YouView {
            id: id.to_string(),
            role: SeatRole::Spectator,
            cards: Vec::new(),
            exchange_drawn: None,
        }),
        (SeatRole::Player, Some(id)) => {
            let cards = game
                .and_then(|game| game.players.iter().find(|player| player.id == id))
                .map(|player| {
                    player
                        .influences
                        .iter()
                        .map(|card| PublicCard {
                            id: card.id.clone(),
                            role: card.role,
                        })
                        .collect()
                })
                .unwrap_or_default();
            let exchange_drawn = match game.map(|game| &game.phase) {
                Some(Phase::AwaitExchange { actor, drawn }) if actor == id => Some(
                    drawn
                        .iter()
                        .map(|card| PublicCard {
                            id: card.id.clone(),
                            role: card.role,
                        })
                        .collect(),
                ),
                _ => None,
            };
            Some(YouView {
                id: id.to_string(),
                role: SeatRole::Player,
                cards,
                exchange_drawn,
            })
        }
        _ => None,
    };

    let legal = match (role, viewer_id, game) {
        (SeatRole::Player, Some(id), Some(game)) => legal_commands(game, id),
        _ => Vec::new(),
    };

    TableSnapshot {
        room_code: room_code.to_string(),
        join_path: format!("/r/{room_code}"),
        host_id: host_id.to_string(),
        started,
        phase_kind: game
            .map(|game| game.phase.kind().to_string())
            .unwrap_or_else(|| "lobby".to_string()),
        phase_label: game
            .map(|game| phase_label(game, &names))
            .unwrap_or_else(|| "Waiting in lobby.".to_string()),
        you,
        players,
        actor_id: game.and_then(|game| {
            if matches!(game.phase, Phase::GameOver { .. }) {
                None
            } else {
                Some(game.actor.clone())
            }
        }),
        waiting_on: game.map(waiting_on).unwrap_or_default(),
        influence_loss_player_id: game.and_then(|game| match &game.phase {
            Phase::AwaitLoseInfluence { player, .. } => Some(player.clone()),
            _ => None,
        }),
        exchange_player_id: game.and_then(|game| match &game.phase {
            Phase::AwaitExchange { actor, .. } => Some(actor.clone()),
            _ => None,
        }),
        prove_claimant_id: game.and_then(|game| match &game.phase {
            Phase::AwaitProve { claimant, .. } => Some(claimant.clone()),
            _ => None,
        }),
        winner_id: game.and_then(|game| match &game.phase {
            Phase::GameOver { winner } => Some(winner.clone()),
            _ => None,
        }),
        treasury: game.map(|game| game.treasury).unwrap_or(0),
        turn: game.map(|game| game.turn).unwrap_or(0),
        log: if log.is_empty() {
            vec!["Waiting in lobby.".to_string()]
        } else {
            log.to_vec()
        },
        legal,
    }
}

pub fn hidden_card_ids(game: &Game, viewer_id: Option<&str>) -> Vec<String> {
    let mut hidden = Vec::new();
    for card in &game.deck {
        hidden.push(card.id.clone());
    }
    for player in &game.players {
        if viewer_id == Some(player.id.as_str()) {
            continue;
        }
        for card in &player.influences {
            hidden.push(card.id.clone());
        }
    }
    if let Phase::AwaitExchange { actor, drawn } = &game.phase {
        if viewer_id != Some(actor.as_str()) {
            for card in drawn {
                hidden.push(card.id.clone());
            }
        }
    }
    hidden
}
