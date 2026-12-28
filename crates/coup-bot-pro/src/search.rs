//! Information-set Monte Carlo search.
//!
//! Shark samples hidden worlds from the public belief, rebuilds a legal table
//! for each sample, applies a candidate command, and rolls the game forward
//! with a fast policy. Opponent private cards from the real table never enter
//! this module.

use crate::belief::Belief;
use crate::policy::{heuristic, Difficulty};
use coup_table::{Action, Command, Game, Observation, Phase, Rng, Role, MAX_PLAYERS};

#[derive(Clone, Copy)]
pub struct Budget {
    pub worlds: usize,
    pub rollout_depth: u8,
}

impl Budget {
    pub fn shark() -> Self {
        Self {
            worlds: 4,
            rollout_depth: 8,
        }
    }
}

pub fn ismcts(obs: &Observation, belief: &Belief, rng: &mut Rng, budget: Budget) -> Command {
    if matches!(
        obs.phase,
        Phase::Prove { .. } | Phase::LoseInfluence { .. } | Phase::Exchange { .. }
    ) {
        return heuristic(Difficulty::Shark, obs, belief, rng);
    }

    let fallback = heuristic(Difficulty::Tactical, obs, belief, rng);
    let mut totals = vec![0.0; obs.legal.len()];
    let mut scored = vec![0u32; obs.legal.len()];
    let mut hands: [Vec<Role>; MAX_PLAYERS] = [
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
    ];
    let mut deck = Vec::new();

    for world in 0..budget.worlds {
        belief.sample_hands(obs, rng, &mut hands, &mut deck);
        if hands[obs.viewer as usize] != obs.own_cards {
            continue;
        }
        let seed = rng.next_u64() ^ ((world as u64) << 17);
        let Ok(base) = Game::from_determinization(obs, &hands, &deck, seed) else {
            continue;
        };
        for (i, cmd) in obs.legal.iter().enumerate() {
            let mut game = base.clone();
            if game.apply(obs.viewer, *cmd).is_err() {
                continue;
            }
            let mut value = rollout(&mut game, obs.viewer, rng, budget.rollout_depth);
            value += honesty_prior(obs, *cmd);
            totals[i] += value;
            scored[i] += 1;
        }
    }

    let mut best_i = obs
        .legal
        .iter()
        .position(|cmd| *cmd == fallback)
        .unwrap_or(0);
    let mut best = f64::NEG_INFINITY;
    let mut any = false;
    for i in 0..obs.legal.len() {
        if scored[i] == 0 {
            continue;
        }
        any = true;
        let mean = totals[i] / scored[i] as f64;
        if mean > best + 1e-9 {
            best = mean;
            best_i = i;
        }
    }
    if any {
        obs.legal[best_i]
    } else {
        fallback
    }
}

fn honesty_prior(obs: &Observation, cmd: Command) -> f64 {
    match cmd {
        Command::Act(Action::Tax) => {
            if obs.own_cards.contains(&Role::Duke) {
                0.12
            } else {
                -0.08
            }
        }
        Command::Act(Action::Steal { .. }) => {
            if obs.own_cards.contains(&Role::Captain) {
                0.10
            } else {
                -0.06
            }
        }
        Command::Act(Action::Assassinate { .. }) => {
            if obs.own_cards.contains(&Role::Assassin) {
                0.10
            } else {
                -0.10
            }
        }
        Command::Act(Action::Exchange) => {
            if obs.own_cards.contains(&Role::Ambassador) {
                0.06
            } else {
                -0.04
            }
        }
        Command::Act(Action::Coup { .. }) => 0.04,
        _ => 0.0,
    }
}

fn rollout(game: &mut Game, viewer: u8, rng: &mut Rng, depth: u8) -> f64 {
    for _ in 0..depth {
        if let Some(winner) = game.winner() {
            return if winner == viewer { 1.0 } else { -1.0 };
        }
        let Some(actor) = game.current_actor() else {
            break;
        };
        let obs = game.observe(actor);
        if obs.legal.is_empty() {
            break;
        }
        let belief = Belief::from_observation(&obs);
        let cmd = heuristic(Difficulty::Tactical, &obs, &belief, rng);
        if game.apply(actor, cmd).is_err() {
            let fallback = obs.legal[0];
            let _ = game.apply(actor, fallback);
        }
    }
    evaluate(game, viewer)
}

fn evaluate(game: &Game, viewer: u8) -> f64 {
    if let Some(winner) = game.winner() {
        return if winner == viewer { 1.0 } else { -1.0 };
    }
    let obs = game.observe(viewer);
    let me = &obs.players[viewer as usize];
    let mut score = me.live as f64 * 0.38 + me.coins as f64 * 0.035;
    for p in 0..obs.n {
        if p != viewer && obs.players[p as usize].alive {
            score -= obs.players[p as usize].live as f64 * 0.24;
            if obs.players[p as usize].coins >= 7 {
                score -= 0.12;
            }
            score -= obs.players[p as usize].coins as f64 * 0.012;
        }
    }
    if me.coins >= 7 {
        score += 0.10;
    }
    score.clamp(-0.95, 0.95)
}
