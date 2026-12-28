//! Shark policy: Tactical core plus belief-calibrated challenges, blocks,
//! 1v1 endgame math, and information-set Monte Carlo on close actions.

use crate::belief::Belief;
use crate::endgame;
use crate::policy::{heuristic, Difficulty};
use crate::search;
use coup_table::{Action, Command, Observation, Phase, Rng, Role};

pub fn choose_shark(obs: &Observation, rng: &mut Rng) -> Command {
    let belief = Belief::from_observation(obs);
    if let Some(cmd) = endgame::one_v_one(obs, &belief) {
        if obs.legal.contains(&cmd) {
            return cmd;
        }
    }
    match obs.phase {
        Phase::ActionChallenge { actor, action, .. } => {
            challenge(obs, &belief, actor, action.claim(), rng)
        }
        Phase::BlockChallenge { blocker, role, .. } => {
            challenge(obs, &belief, blocker, Some(role), rng)
        }
        Phase::Block { action, .. } => block(obs, &belief, action, rng),
        Phase::Action { .. } => {
            let solid = punish_bluff_action(obs, &belief);
            if obs.living_count() == 2 && obs.players[obs.viewer as usize].live == 1 {
                return if obs.legal.contains(&solid) {
                    solid
                } else {
                    heuristic(Difficulty::Tactical, obs, &belief, rng)
                };
            }
            let tactical = heuristic(Difficulty::Tactical, obs, &belief, rng);
            if obs.players[obs.viewer as usize].coins >= 6 {
                let searched = search::ismcts(obs, &belief, rng, search::Budget::shark());
                if matches!(searched, Command::Act(Action::Coup { .. }))
                    && obs.legal.contains(&searched)
                {
                    return searched;
                }
            }
            tactical
        }
        _ => heuristic(Difficulty::Shark, obs, &belief, rng),
    }
}

fn repeated_block(obs: &Observation, claimant: u8, role: Role) -> bool {
    let mut n = 0u8;
    for event in obs.log.iter().rev().take(12) {
        if let coup_table::PublicEvent::Block {
            player,
            role: blocked,
        } = *event
        {
            if player == claimant && blocked == role {
                n += 1;
            }
        }
    }
    n >= 1
}

fn punish_bluff_action(obs: &Observation, belief: &Belief) -> Command {
    let me = obs.viewer;
    let my = &obs.players[me as usize];
    let opp = (0..obs.n).find(|p| *p != me && obs.players[*p as usize].alive);
    if my.coins >= 7 {
        if let Some(t) = opp {
            return Command::Act(Action::Coup { target: t });
        }
    }
    if obs.living_count() == 2 && my.live == 1 {
        if belief.holds(Role::Duke) {
            return Command::Act(Action::Tax);
        }
        return Command::Act(Action::ForeignAid);
    }
    if belief.holds(Role::Duke) {
        return Command::Act(Action::Tax);
    }
    if belief.holds(Role::Assassin) && my.coins >= 3 {
        if let Some(t) = opp {
            return Command::Act(Action::Assassinate { target: t });
        }
    }
    if belief.holds(Role::Captain) {
        if let Some(t) = opp {
            if obs.players[t as usize].coins > 0 && !repeated_block(obs, t, Role::Captain) {
                return Command::Act(Action::Steal { target: t });
            }
        }
    }
    if belief.holds(Role::Ambassador) {
        return Command::Act(Action::Exchange);
    }
    if my.coins <= 2 {
        Command::Act(Action::ForeignAid)
    } else {
        Command::Act(Action::Income)
    }
}

fn challenge(
    obs: &Observation,
    belief: &Belief,
    _claimant: u8,
    role: Option<Role>,
    rng: &mut Rng,
) -> Command {
    let Some(role) = role else {
        return Command::Pass;
    };
    if belief.remaining_of(role) == 0 {
        return Command::Challenge;
    }
    heuristic(Difficulty::Tactical, obs, belief, rng)
}

fn block(obs: &Observation, belief: &Belief, action: Action, rng: &mut Rng) -> Command {
    let me = obs.viewer;
    let live = obs.players[me as usize].live;
    match action {
        Action::Assassinate { target } if target == me => {
            if belief.holds(Role::Contessa) || live == 1 {
                Command::Block(Role::Contessa)
            } else {
                Command::Pass
            }
        }
        Action::Steal { target } if target == me => {
            if belief.holds(Role::Captain) {
                Command::Block(Role::Captain)
            } else if belief.holds(Role::Ambassador) {
                Command::Block(Role::Ambassador)
            } else if live == 2 && obs.players[me as usize].coins >= 2 && rng.gen_f64() < 0.20 {
                Command::Block(Role::Captain)
            } else {
                Command::Pass
            }
        }
        Action::ForeignAid => {
            if belief.holds(Role::Duke) {
                Command::Block(Role::Duke)
            } else {
                Command::Pass
            }
        }
        _ => Command::Pass,
    }
}
