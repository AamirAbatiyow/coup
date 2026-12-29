use crate::narrate::phase_label;
use coup_engine::{
    claimed_role_for_action, hidden_card_ids_for_viewer, legal_moves_for_player,
    project_state_for_player, Action, ChallengeSource, Command, GameState, Phase, ProjectedCard,
    ProjectedPhase, PublicCard, Role,
};
use serde::Serialize;
use std::collections::HashMap;

#[derive(Clone, Debug, Serialize)]
pub struct SnapshotPlayer {
    pub id: String,
    pub name: String,
    pub coins: i32,
    #[serde(rename = "influenceCount")]
    pub influence_count: usize,
    pub revealed: Vec<PublicCard>,
    pub alive: bool,
    pub connected: bool,
    pub host: bool,
    pub bot: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub difficulty: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct YouView {
    pub id: String,
    pub role: String,
    pub cards: Vec<PublicCard>,
    #[serde(rename = "exchangeDrawn")]
    pub exchange_drawn: Option<Vec<PublicCard>>,
}

#[derive(Clone, Debug, Serialize)]
pub struct TableSnapshot {
    #[serde(rename = "roomCode")]
    pub room_code: String,
    #[serde(rename = "joinPath")]
    pub join_path: String,
    #[serde(rename = "hostId")]
    pub host_id: String,
    pub started: bool,
    #[serde(rename = "phaseKind")]
    pub phase_kind: String,
    #[serde(rename = "phaseLabel")]
    pub phase_label: String,
    pub you: Option<YouView>,
    pub players: Vec<SnapshotPlayer>,
    #[serde(rename = "actorId")]
    pub actor_id: Option<String>,
    #[serde(rename = "waitingOn")]
    pub waiting_on: Vec<String>,
    #[serde(rename = "influenceLossPlayerId")]
    pub influence_loss_player_id: Option<String>,
    #[serde(rename = "exchangePlayerId")]
    pub exchange_player_id: Option<String>,
    #[serde(rename = "proveClaimantId")]
    pub prove_claimant_id: Option<String>,
    #[serde(rename = "winnerId")]
    pub winner_id: Option<String>,
    pub pending: Option<PendingView>,
    pub treasury: i32,
    #[serde(rename = "deckCount")]
    pub deck_count: usize,
    pub turn: u32,
    #[serde(rename = "turnId")]
    pub turn_id: u32,
    #[serde(rename = "windowId")]
    pub window_id: u64,
    pub log: Vec<String>,
    pub legal: Vec<Command>,
    #[serde(rename = "tableEvents")]
    pub table_events: Vec<TableEvent>,
}

#[derive(Clone, Debug, Serialize)]
pub struct TableEvent {
    pub seq: u64,
    pub kind: String,
    #[serde(rename = "playerId")]
    pub player_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<Role>,
}

#[derive(Clone, Debug, Serialize)]
pub struct PendingView {
    #[serde(rename = "actionKind")]
    pub action_kind: String,
    #[serde(rename = "actorId")]
    pub actor_id: String,
    #[serde(rename = "targetId")]
    pub target_id: Option<String>,
    #[serde(rename = "claimedRole")]
    pub claimed_role: Option<Role>,
    #[serde(rename = "blockerId")]
    pub blocker_id: Option<String>,
    #[serde(rename = "blockRole")]
    pub block_role: Option<Role>,
}

#[derive(Clone, Debug)]
pub struct SeatView {
    pub id: String,
    pub name: String,
    pub connected: bool,
    pub bot: bool,
    pub difficulty: Option<String>,
}

#[derive(Clone, Debug)]
pub struct RoomView {
    pub code: String,
    pub host_id: String,
    pub started: bool,
    pub seats: Vec<SeatView>,
    pub game: Option<GameState>,
    pub log: Vec<String>,
    pub window_id: u64,
    pub table_events: Vec<TableEvent>,
}

fn visible_cards(cards: &[ProjectedCard]) -> Vec<PublicCard> {
    cards
        .iter()
        .filter_map(|card| match card {
            ProjectedCard::Visible { id, role } => Some(PublicCard {
                id: id.clone(),
                role: *role,
            }),
            ProjectedCard::Hidden => None,
        })
        .collect()
}

fn pending_from_action(action: &Action, actor_id: &str) -> PendingView {
    PendingView {
        action_kind: action.kind().to_string(),
        actor_id: actor_id.to_string(),
        target_id: action.target().map(str::to_string),
        claimed_role: claimed_role_for_action(action),
        blocker_id: None,
        block_role: None,
    }
}

fn pending_resolution(game: Option<&GameState>) -> Option<PendingView> {
    let game = game?;
    match &game.phase {
        Phase::AwaitActionChallenge {
            actor,
            action,
            claimed_role,
            ..
        } => {
            let mut pending = pending_from_action(action, actor);
            pending.claimed_role = Some(*claimed_role);
            Some(pending)
        }
        Phase::AwaitBlock { actor, action, .. } => Some(pending_from_action(action, actor)),
        Phase::AwaitBlockChallenge {
            actor,
            action,
            blocker,
            claimed_role,
            ..
        } => {
            let mut pending = pending_from_action(action, actor);
            pending.blocker_id = Some(blocker.clone());
            pending.block_role = Some(*claimed_role);
            Some(pending)
        }
        Phase::AwaitProve {
            claimant,
            claimed_role,
            source,
            action,
            actor,
            ..
        } => {
            let mut pending = pending_from_action(action, actor);
            if *source == ChallengeSource::Action {
                pending.claimed_role = Some(*claimed_role);
            } else {
                pending.blocker_id = Some(claimant.clone());
                pending.block_role = Some(*claimed_role);
            }
            Some(pending)
        }
        _ => None,
    }
}

fn waiting_on(game: &GameState) -> Vec<String> {
    match &game.phase {
        Phase::AwaitAction { actor } => vec![actor.clone()],
        Phase::AwaitActionChallenge { pending, .. }
        | Phase::AwaitBlock { pending, .. }
        | Phase::AwaitBlockChallenge { pending, .. } => pending.clone(),
        Phase::AwaitProve { claimant, .. } => vec![claimant.clone()],
        Phase::AwaitLoseInfluence { player, .. } => vec![player.clone()],
        Phase::AwaitExchange { actor, .. } => vec![actor.clone()],
        Phase::GameOver { .. } => Vec::new(),
    }
}

pub fn build_snapshot(room: &RoomView, viewer_id: Option<&str>, role: &str) -> TableSnapshot {
    let game = room.game.as_ref();
    let names: HashMap<String, String> = room
        .seats
        .iter()
        .map(|seat| (seat.id.clone(), seat.name.clone()))
        .collect();
    let projected = match (game, viewer_id, role) {
        (Some(game), Some(viewer), "player")
            if game.players.iter().any(|player| player.id == viewer) =>
        {
            Some(project_state_for_player(game, viewer))
        }
        _ => None,
    };

    let players = room
        .seats
        .iter()
        .map(|seat| {
            let seated = game.and_then(|game| game.players.iter().find(|player| player.id == seat.id));
            let projected_player = projected.as_ref().and_then(|view| {
                view.players.iter().find(|player| player.id == seat.id)
            });
            SnapshotPlayer {
                id: seat.id.clone(),
                name: seat.name.clone(),
                coins: seated.map(|player| player.coins).unwrap_or(0),
                influence_count: projected_player
                    .map(|player| player.influence_count)
                    .or_else(|| seated.map(|player| player.influences.len()))
                    .unwrap_or(0),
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
                alive: seated.map(|player| !player.influences.is_empty()).unwrap_or(true),
                connected: seat.connected,
                host: seat.id == room.host_id,
                bot: seat.bot,
                difficulty: seat.difficulty.clone(),
            }
        })
        .collect();

    let you_seat = if role == "player" {
        viewer_id.and_then(|id| room.seats.iter().find(|seat| seat.id == id))
    } else {
        None
    };
    let own_projected = projected.as_ref().and_then(|view| {
        viewer_id.and_then(|id| view.players.iter().find(|player| player.id == id))
    });
    let exchange_drawn = match (&projected, viewer_id) {
        (Some(view), Some(viewer)) => match &view.phase {
            ProjectedPhase::Exchange { actor, drawn, .. } if actor == viewer => {
                Some(visible_cards(drawn))
            }
            _ => None,
        },
        _ => None,
    };

    let you = if role == "spectator" {
        viewer_id.map(|id| YouView {
            id: id.to_string(),
            role: "spectator".into(),
            cards: Vec::new(),
            exchange_drawn: None,
        })
    } else {
        you_seat.map(|seat| YouView {
            id: seat.id.clone(),
            role: "player".into(),
            cards: own_projected
                .map(|player| visible_cards(&player.influences))
                .unwrap_or_default(),
            exchange_drawn,
        })
    };

    TableSnapshot {
        room_code: room.code.clone(),
        join_path: format!("/?room={}", room.code),
        host_id: room.host_id.clone(),
        started: room.started,
        phase_kind: game
            .map(|game| game.phase.kind().to_string())
            .unwrap_or_else(|| "lobby".into()),
        phase_label: phase_label(game, &names),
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
        pending: pending_resolution(game),
        treasury: game.map(|game| game.treasury).unwrap_or(0),
        deck_count: game.map(|game| game.deck.len()).unwrap_or(0),
        turn: game.map(|game| game.turn).unwrap_or(0),
        turn_id: game.map(|game| game.turn).unwrap_or(0),
        window_id: room.window_id,
        log: if room.log.is_empty() {
            vec!["Waiting in lobby.".into()]
        } else {
            room.log.clone()
        },
        table_events: room.table_events.clone(),
        legal: match (role, viewer_id, game) {
            ("player", Some(viewer), Some(game))
                if game.players.iter().any(|player| player.id == viewer) =>
            {
                legal_moves_for_player(game, viewer)
            }
            _ => Vec::new(),
        },
    }
}

pub fn hidden_ids_for_viewer(game: &GameState, viewer_id: Option<&str>) -> Vec<String> {
    if let Some(viewer) = viewer_id {
        if game.players.iter().any(|player| player.id == viewer) {
            return hidden_card_ids_for_viewer(game, viewer);
        }
    }
    let mut hidden = Vec::new();
    for card in &game.deck {
        hidden.push(card.id.clone());
    }
    for player in &game.players {
        for card in &player.influences {
            hidden.push(card.id.clone());
        }
    }
    if let Phase::AwaitExchange { drawn, .. } = &game.phase {
        for card in drawn {
            hidden.push(card.id.clone());
        }
    }
    hidden
}

pub fn find_leaked_card_ids(frame: &str, hidden_ids: &[String]) -> Vec<String> {
    hidden_ids
        .iter()
        .filter(|id| frame.contains(&format!("\"{id}\"")))
        .cloned()
        .collect()
}
