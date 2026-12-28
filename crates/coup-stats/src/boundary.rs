use crate::domain::{ActionKind, Role};
use crate::error::{invalid_log, StatsError};
use crate::event::GameEvent;
use crate::ids::PlayerId;
use std::collections::HashSet;

/// Decode a JSON event log at the crate boundary.
pub fn parse_event_log(json: &str) -> Result<Vec<GameEvent>, StatsError> {
    serde_json::from_str(json).map_err(|err| StatsError::InvalidJson(err.to_string()))
}

/// Validate a decoded log and return the seated player ids in table order.
pub(crate) fn validate_log(events: &[GameEvent]) -> Result<ValidatedLog, StatsError> {
    let Some(GameEvent::GameStarted {
        room_id,
        game_id,
        seats,
    }) = events.first()
    else {
        return Err(invalid_log("log must start with game_started"));
    };

    if seats.len() < 2 || seats.len() > 6 {
        return Err(invalid_log("coup seats 2 to 6 players"));
    }

    let mut seen = HashSet::new();
    for seat in seats {
        if seat.id.as_str().is_empty() {
            return Err(invalid_log("player id must not be empty"));
        }
        if !seen.insert(seat.id.clone()) {
            return Err(invalid_log(format!("duplicate player {}", seat.id)));
        }
        if seat.influence == 0 {
            return Err(invalid_log(format!(
                "player {} must start with influence",
                seat.id
            )));
        }
    }

    let players: Vec<PlayerId> = seats.iter().map(|seat| seat.id.clone()).collect();
    let mut saw_deal = false;
    let mut saw_game_over = false;
    let mut open_claim: Option<(PlayerId, Role)> = None;
    let mut claim_challenged = false;

    for (index, event) in events.iter().enumerate() {
        if saw_game_over {
            return Err(invalid_log("events after game_over are not allowed"));
        }

        match event {
            GameEvent::GameStarted { .. } => {
                if index != 0 {
                    return Err(invalid_log("game_started may appear only once"));
                }
            }
            GameEvent::CardsDealt { hands } => {
                if saw_deal {
                    return Err(invalid_log("cards_dealt may appear only once"));
                }
                if hands.len() != players.len() {
                    return Err(invalid_log("cards_dealt must include every seated player"));
                }
                let mut dealt = HashSet::new();
                for hand in hands {
                    require_player(&players, &hand.player)?;
                    if !dealt.insert(hand.player.clone()) {
                        return Err(invalid_log(format!(
                            "duplicate dealt hand for {}",
                            hand.player
                        )));
                    }
                    if hand.roles.is_empty() {
                        return Err(invalid_log(format!(
                            "dealt hand for {} is empty",
                            hand.player
                        )));
                    }
                }
                saw_deal = true;
            }
            GameEvent::ActionDeclared {
                actor,
                action,
                target,
            } => {
                require_player(&players, actor)?;
                if open_claim.is_some() {
                    return Err(invalid_log("action declared while a claim is unresolved"));
                }
                if let Some(target) = target {
                    require_player(&players, target)?;
                    if target == actor {
                        return Err(invalid_log("action target must be another player"));
                    }
                } else if matches!(
                    action,
                    ActionKind::Coup | ActionKind::Assassinate | ActionKind::Steal
                ) {
                    return Err(invalid_log("targeted action is missing a target"));
                }
                if let Some(role) = action.claimed_role() {
                    open_claim = Some((actor.clone(), role));
                    claim_challenged = false;
                }
            }
            GameEvent::BlockDeclared { blocker, claimed } => {
                require_player(&players, blocker)?;
                if open_claim.is_some() {
                    return Err(invalid_log("block declared while a claim is unresolved"));
                }
                open_claim = Some((blocker.clone(), *claimed));
                claim_challenged = false;
            }
            GameEvent::ChallengeDeclared {
                challenger,
                claimant,
                claimed,
            } => {
                require_player(&players, challenger)?;
                require_open_claim(&open_claim, claimant, *claimed)?;
                if challenger == claimant {
                    return Err(invalid_log("a player cannot challenge their own claim"));
                }
                if claim_challenged {
                    return Err(invalid_log("claim already has a challenger"));
                }
                claim_challenged = true;
            }
            GameEvent::ClaimProved {
                claimant,
                claimed,
                challenger,
            }
            | GameEvent::ClaimConceded {
                claimant,
                claimed,
                challenger,
            } => {
                require_player(&players, challenger)?;
                require_open_claim(&open_claim, claimant, *claimed)?;
                if !claim_challenged {
                    return Err(invalid_log("claim proved or conceded without a challenge"));
                }
                open_claim = None;
                claim_challenged = false;
            }
            GameEvent::ClaimUnchallenged { claimant, claimed } => {
                require_open_claim(&open_claim, claimant, *claimed)?;
                if claim_challenged {
                    return Err(invalid_log(
                        "challenged claim cannot resolve as unchallenged",
                    ));
                }
                open_claim = None;
            }
            GameEvent::CoinsChanged { player, .. } => {
                require_player(&players, player)?;
            }
            GameEvent::InfluenceRevealed { player, source, .. } => {
                require_player(&players, player)?;
                if let Some(source) = source {
                    require_player(&players, source)?;
                }
            }
            GameEvent::CardReplaced { player, .. }
            | GameEvent::ExchangeCompleted { player, .. } => {
                require_player(&players, player)?;
            }
            GameEvent::PlayerEliminated { player } => {
                require_player(&players, player)?;
            }
            GameEvent::GameOver { winner } => {
                require_player(&players, winner)?;
                if open_claim.is_some() {
                    return Err(invalid_log("game_over arrived with an unresolved claim"));
                }
                saw_game_over = true;
            }
        }
    }

    Ok(ValidatedLog {
        room_id: room_id.clone(),
        game_id: game_id.clone(),
        players,
        saw_game_over,
    })
}

fn require_player(players: &[PlayerId], player: &PlayerId) -> Result<(), StatsError> {
    if players.iter().any(|id| id == player) {
        Ok(())
    } else {
        Err(invalid_log(format!("unknown player {player}")))
    }
}

fn require_open_claim(
    open_claim: &Option<(PlayerId, Role)>,
    claimant: &PlayerId,
    claimed: Role,
) -> Result<(), StatsError> {
    match open_claim {
        Some((open_claimant, open_role)) if open_claimant == claimant && *open_role == claimed => {
            Ok(())
        }
        Some(_) => Err(invalid_log(
            "claim resolution does not match the open claim",
        )),
        None => Err(invalid_log("claim resolution arrived with no open claim")),
    }
}

#[derive(Clone, Debug)]
pub(crate) struct ValidatedLog {
    pub room_id: crate::ids::RoomId,
    pub game_id: crate::ids::GameId,
    pub players: Vec<PlayerId>,
    pub saw_game_over: bool,
}
