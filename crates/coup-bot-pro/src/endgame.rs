//! Exact 1v1 Coup timing from public coins and influence.

use crate::belief::Belief;
use coup_table::{Action, Command, Observation, Role};

pub fn one_v_one(obs: &Observation, belief: &Belief) -> Option<Command> {
    if obs.living_count() != 2 {
        return None;
    }
    let me = obs.viewer;
    let opp = (0..obs.n).find(|p| *p != me && obs.players[*p as usize].alive)?;
    let my = &obs.players[me as usize];
    let their = &obs.players[opp as usize];

    match obs.phase {
        coup_table::Phase::Action { actor } if actor == me => {
            if my.coins >= 7 && their.live == 1 {
                return Some(Command::Act(Action::Coup { target: opp }));
            }
            if my.coins >= 10 {
                return Some(Command::Act(Action::Coup { target: opp }));
            }
            if my.coins >= 7 && their.coins >= 7 {
                return Some(Command::Act(Action::Coup { target: opp }));
            }
            if my.coins >= 7 && my.live == 1 {
                return Some(Command::Act(Action::Coup { target: opp }));
            }
            if my.coins >= 3
                && belief.holds(Role::Assassin)
                && their.live == 1
                && belief.prob_holds(obs, opp, Role::Contessa) < 0.55
            {
                return Some(Command::Act(Action::Assassinate { target: opp }));
            }
            None
        }
        coup_table::Phase::Block {
            action: Action::Assassinate { target },
            ..
        } if target == me && my.live == 1 => Some(Command::Block(Role::Contessa)),
        _ => None,
    }
}
