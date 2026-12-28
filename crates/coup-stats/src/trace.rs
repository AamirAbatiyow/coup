use crate::boundary::ValidatedLog;
use crate::domain::{ActionKind, InfluenceLossReason, PlayerSnapshot, Role, Seat};
use crate::error::{invalid_log, StatsError};
use crate::event::GameEvent;
use crate::ids::PlayerId;
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub(crate) struct ClaimFact {
    pub claimant: PlayerId,
    pub outcome: ClaimOutcome,
    pub held_claimed_role: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ClaimOutcome {
    Unchallenged,
    Proved,
    Conceded,
}

impl ClaimOutcome {
    pub fn survived(self) -> bool {
        matches!(self, Self::Unchallenged | Self::Proved)
    }
}

#[derive(Clone, Debug)]
pub(crate) struct GameTrace {
    pub validated: ValidatedLog,
    pub seats: Vec<Seat>,
    pub claims: Vec<ClaimFact>,
    pub players: HashMap<PlayerId, PlayerCounters>,
    pub snapshots: Vec<Vec<PlayerSnapshot>>,
    pub winner: Option<PlayerId>,
    pub hands_complete: bool,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct PlayerCounters {
    pub name: String,
    pub actions: u32,
    pub claims: u32,
    pub challenges_made: u32,
    pub successful_challenges: u32,
    pub failed_challenges: u32,
    pub taxes_declared: u32,
    pub taxes_resolved: u32,
    pub assassinations_declared: u32,
    pub coups_declared: u32,
    pub influence_removed: u32,
    pub coins: u32,
    pub influence: u8,
    pub eliminated: bool,
}

#[derive(Clone, Debug)]
struct OpenClaim {
    claimant: PlayerId,
    role: Role,
    action: Option<ActionKind>,
    challenger: Option<PlayerId>,
    held_claimed_role: Option<bool>,
}

/// Fold a validated event stream into claim facts, counters, and standings.
pub(crate) fn reconstruct(
    events: &[GameEvent],
    validated: ValidatedLog,
) -> Result<GameTrace, StatsError> {
    let GameEvent::GameStarted { seats, .. } = &events[0] else {
        return Err(invalid_log("log must start with game_started"));
    };

    let mut players = HashMap::new();
    for seat in seats {
        players.insert(
            seat.id.clone(),
            PlayerCounters {
                name: seat.name.clone(),
                coins: seat.coins,
                influence: seat.influence,
                ..PlayerCounters::default()
            },
        );
    }

    let mut hands: HashMap<PlayerId, Vec<Role>> = HashMap::new();
    let mut claims = Vec::new();
    let mut snapshots = vec![table_snapshot(seats, &players)];
    let mut open_claim: Option<OpenClaim> = None;
    let mut pending_tax: Option<PlayerId> = None;
    let mut winner = None;
    let mut hands_complete = false;

    for event in events.iter().skip(1) {
        match event {
            GameEvent::GameStarted { .. } => {}
            GameEvent::CardsDealt { hands: dealt } => {
                hands.clear();
                for hand in dealt {
                    hands.insert(hand.player.clone(), hand.roles.clone());
                }
                hands_complete = validated
                    .players
                    .iter()
                    .all(|player| hands.get(player).is_some_and(|roles| !roles.is_empty()));
            }
            GameEvent::ActionDeclared { actor, action, .. } => {
                let counters = counters_mut(&mut players, actor)?;
                counters.actions += 1;
                match action {
                    ActionKind::Tax => counters.taxes_declared += 1,
                    ActionKind::Assassinate => counters.assassinations_declared += 1,
                    ActionKind::Coup => counters.coups_declared += 1,
                    ActionKind::Income
                    | ActionKind::ForeignAid
                    | ActionKind::Steal
                    | ActionKind::Exchange => {}
                }
                pending_tax = None;
                if let Some(role) = action.claimed_role() {
                    counters.claims += 1;
                    open_claim = Some(OpenClaim {
                        claimant: actor.clone(),
                        role,
                        action: Some(*action),
                        challenger: None,
                        held_claimed_role: held_role(&hands, actor, role),
                    });
                    if action.is_tax() {
                        pending_tax = Some(actor.clone());
                    }
                }
            }
            GameEvent::BlockDeclared { blocker, claimed } => {
                let counters = counters_mut(&mut players, blocker)?;
                counters.claims += 1;
                pending_tax = None;
                open_claim = Some(OpenClaim {
                    claimant: blocker.clone(),
                    role: *claimed,
                    action: None,
                    challenger: None,
                    held_claimed_role: held_role(&hands, blocker, *claimed),
                });
            }
            GameEvent::ChallengeDeclared {
                challenger,
                claimant,
                claimed,
            } => {
                let claim = open_claim
                    .as_mut()
                    .ok_or_else(|| invalid_log("challenge arrived with no open claim"))?;
                if claim.claimant != *claimant || claim.role != *claimed {
                    return Err(invalid_log("challenge does not match the open claim"));
                }
                claim.challenger = Some(challenger.clone());
                counters_mut(&mut players, challenger)?.challenges_made += 1;
            }
            GameEvent::ClaimProved {
                claimant, claimed, ..
            } => {
                let claim = take_claim(&mut open_claim, claimant, *claimed)?;
                if let Some(challenger) = &claim.challenger {
                    counters_mut(&mut players, challenger)?.failed_challenges += 1;
                }
                if claim.action == Some(ActionKind::Tax) {
                    counters_mut(&mut players, claimant)?.taxes_resolved += 1;
                    pending_tax = None;
                }
                remove_role(&mut hands, claimant, *claimed)?;
                claims.push(finish_claim(claim, ClaimOutcome::Proved));
            }
            GameEvent::ClaimConceded {
                claimant, claimed, ..
            } => {
                let claim = take_claim(&mut open_claim, claimant, *claimed)?;
                if let Some(challenger) = &claim.challenger {
                    counters_mut(&mut players, challenger)?.successful_challenges += 1;
                }
                pending_tax = None;
                claims.push(finish_claim(claim, ClaimOutcome::Conceded));
            }
            GameEvent::ClaimUnchallenged { claimant, claimed } => {
                let claim = take_claim(&mut open_claim, claimant, *claimed)?;
                if claim.action == Some(ActionKind::Tax) {
                    counters_mut(&mut players, claimant)?.taxes_resolved += 1;
                    pending_tax = None;
                }
                claims.push(finish_claim(claim, ClaimOutcome::Unchallenged));
            }
            GameEvent::CoinsChanged { player, coins } => {
                counters_mut(&mut players, player)?.coins = *coins;
                snapshots.push(table_snapshot(seats, &players));
            }
            GameEvent::InfluenceRevealed {
                player,
                role,
                reason,
                source,
            } => {
                {
                    let counters = counters_mut(&mut players, player)?;
                    if counters.influence == 0 {
                        return Err(invalid_log(format!(
                            "{player} revealed influence with none remaining"
                        )));
                    }
                    counters.influence -= 1;
                    if counters.influence == 0 {
                        counters.eliminated = true;
                    }
                }
                remove_role(&mut hands, player, *role)?;
                if matches!(
                    reason,
                    InfluenceLossReason::Coup | InfluenceLossReason::Assassinate
                ) {
                    if let Some(source) = source {
                        if source != player {
                            counters_mut(&mut players, source)?.influence_removed += 1;
                        }
                    }
                }
                snapshots.push(table_snapshot(seats, &players));
            }
            GameEvent::CardReplaced { player, drawn } => {
                if let Some(hand) = hands.get_mut(player) {
                    hand.push(*drawn);
                }
            }
            GameEvent::ExchangeCompleted { player, kept } => {
                if hands_complete {
                    hands.insert(player.clone(), kept.clone());
                }
            }
            GameEvent::PlayerEliminated { player } => {
                let counters = counters_mut(&mut players, player)?;
                counters.eliminated = true;
                counters.influence = 0;
                counters.coins = 0;
                if let Some(hand) = hands.get_mut(player) {
                    hand.clear();
                }
                snapshots.push(table_snapshot(seats, &players));
            }
            GameEvent::GameOver {
                winner: game_winner,
            } => {
                winner = Some(game_winner.clone());
            }
        }
    }

    if pending_tax.is_some() && winner.is_some() {
        return Err(invalid_log("game ended with an unresolved tax"));
    }

    Ok(GameTrace {
        validated,
        seats: seats.clone(),
        claims,
        players,
        snapshots,
        winner,
        hands_complete,
    })
}

fn finish_claim(claim: OpenClaim, outcome: ClaimOutcome) -> ClaimFact {
    ClaimFact {
        claimant: claim.claimant,
        outcome,
        held_claimed_role: claim.held_claimed_role,
    }
}

fn take_claim(
    open_claim: &mut Option<OpenClaim>,
    claimant: &PlayerId,
    claimed: Role,
) -> Result<OpenClaim, StatsError> {
    let claim = open_claim
        .take()
        .ok_or_else(|| invalid_log("claim resolution arrived with no open claim"))?;
    if claim.claimant != *claimant || claim.role != claimed {
        return Err(invalid_log(
            "claim resolution does not match the open claim",
        ));
    }
    Ok(claim)
}

fn held_role(hands: &HashMap<PlayerId, Vec<Role>>, player: &PlayerId, role: Role) -> Option<bool> {
    hands.get(player).map(|hand| hand.contains(&role))
}

fn remove_role(
    hands: &mut HashMap<PlayerId, Vec<Role>>,
    player: &PlayerId,
    role: Role,
) -> Result<(), StatsError> {
    let Some(hand) = hands.get_mut(player) else {
        return Ok(());
    };
    if let Some(index) = hand.iter().position(|held| *held == role) {
        hand.remove(index);
        Ok(())
    } else if hand.is_empty() {
        Ok(())
    } else {
        Err(invalid_log(format!(
            "{player} revealed {role:?} that was not in the authoritative hand"
        )))
    }
}

fn counters_mut<'a>(
    players: &'a mut HashMap<PlayerId, PlayerCounters>,
    player: &PlayerId,
) -> Result<&'a mut PlayerCounters, StatsError> {
    players
        .get_mut(player)
        .ok_or_else(|| invalid_log(format!("unknown player {player}")))
}

fn table_snapshot(
    seats: &[Seat],
    players: &HashMap<PlayerId, PlayerCounters>,
) -> Vec<PlayerSnapshot> {
    seats
        .iter()
        .map(|seat| {
            let counters = players.get(&seat.id);
            PlayerSnapshot {
                id: seat.id.clone(),
                name: seat.name.clone(),
                coins: counters.map(|c| c.coins).unwrap_or(seat.coins),
                influence: counters.map(|c| c.influence).unwrap_or(seat.influence),
                eliminated: counters.map(|c| c.eliminated).unwrap_or(false),
            }
        })
        .collect()
}
