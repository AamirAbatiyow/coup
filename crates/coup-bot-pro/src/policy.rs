use crate::belief::Belief;
use crate::endgame;
use coup_table::{Action, Command, Observation, Phase, Rng, Role};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Difficulty {
    Casual,
    Tactical,
    Shark,
}

impl Difficulty {
    pub fn name(self) -> &'static str {
        match self {
            Difficulty::Casual => "Casual",
            Difficulty::Tactical => "Tactical",
            Difficulty::Shark => "Shark",
        }
    }
}

pub fn choose(difficulty: Difficulty, obs: &Observation, rng: &mut Rng) -> Command {
    if obs.legal.len() == 1 {
        return obs.legal[0];
    }
    let belief = Belief::from_observation(obs);
    if difficulty == Difficulty::Casual && rng.gen_f64() < 0.28 {
        return obs.legal[rng.gen_range(obs.legal.len())];
    }
    if difficulty == Difficulty::Shark {
        if let Some(cmd) = endgame::one_v_one(obs, &belief) {
            if obs.legal.contains(&cmd) {
                return cmd;
            }
        }
        return crate::shark::choose_shark(obs, rng);
    }
    if difficulty == Difficulty::Tactical {
        if let Some(cmd) = endgame::one_v_one(obs, &belief) {
            if obs.legal.contains(&cmd) {
                return cmd;
            }
        }
    }
    heuristic(difficulty, obs, &belief, rng)
}

pub fn heuristic(
    difficulty: Difficulty,
    obs: &Observation,
    belief: &Belief,
    rng: &mut Rng,
) -> Command {
    match obs.phase {
        Phase::Action { actor } if actor == obs.viewer => pick_action(difficulty, obs, belief, rng),
        Phase::ActionChallenge { actor, action, .. } => {
            pick_challenge(difficulty, obs, belief, actor, action.claim(), rng)
        }
        Phase::Block { actor, action, .. } => {
            pick_block(difficulty, obs, belief, actor, action, rng)
        }
        Phase::BlockChallenge { blocker, role, .. } => {
            pick_challenge(difficulty, obs, belief, blocker, Some(role), rng)
        }
        Phase::Prove { role, .. } => pick_prove(obs, role),
        Phase::LoseInfluence { .. } => pick_reveal(obs, belief),
        Phase::Exchange { .. } => pick_exchange(obs),
        _ => obs.legal[0],
    }
}

fn pick_action(
    difficulty: Difficulty,
    obs: &Observation,
    belief: &Belief,
    rng: &mut Rng,
) -> Command {
    let me = obs.viewer;
    let my = &obs.players[me as usize];
    if my.coins >= 10 {
        return coup_best_target(obs, belief);
    }

    let threat = richest_opponent(obs);
    if my.coins >= 7 {
        if let Some(t) = threat {
            if obs.players[t as usize].live == 1 || obs.living_count() == 2 || my.coins >= 8 {
                return Command::Act(Action::Coup { target: t });
            }
        }
    }
    if obs.living_count() == 2 && my.live == 1 && my.coins < 7 && difficulty != Difficulty::Casual {
        if belief.holds(Role::Duke) {
            return Command::Act(Action::Tax);
        }
        return Command::Act(Action::ForeignAid);
    }

    let bluff = match difficulty {
        Difficulty::Casual => 0.18,
        Difficulty::Tactical => 0.16,
        Difficulty::Shark => 0.10,
    };

    if belief.holds(Role::Assassin) && my.coins >= 3 {
        if let Some(t) = weakest_opponent(obs) {
            if obs.players[t as usize].live == 1 || belief.prob_holds(obs, t, Role::Contessa) < 0.5
            {
                return Command::Act(Action::Assassinate { target: t });
            }
        }
    }

    if belief.holds(Role::Duke) {
        return Command::Act(Action::Tax);
    }
    if belief.holds(Role::Captain) {
        if let Some(t) = richest_opponent(obs) {
            if obs.players[t as usize].coins > 0 && !recent_steal_block(obs, t) {
                return Command::Act(Action::Steal { target: t });
            }
        }
    }
    if belief.holds(Role::Ambassador) && difficulty != Difficulty::Casual {
        return Command::Act(Action::Exchange);
    }

    if my.coins >= 3 && rng.gen_f64() < bluff {
        if let Some(t) = weakest_opponent(obs) {
            return Command::Act(Action::Assassinate { target: t });
        }
    }
    if rng.gen_f64() < bluff + 0.08 {
        return Command::Act(Action::Tax);
    }
    if let Some(t) = richest_opponent(obs) {
        if obs.players[t as usize].coins >= 2 && rng.gen_f64() < bluff {
            return Command::Act(Action::Steal { target: t });
        }
    }

    if difficulty == Difficulty::Casual && rng.gen_f64() < 0.45 {
        return Command::Act(Action::Income);
    }
    if my.coins <= 2 {
        Command::Act(Action::ForeignAid)
    } else if difficulty == Difficulty::Casual {
        Command::Act(Action::Income)
    } else {
        Command::Act(Action::Tax)
    }
}

fn pick_challenge(
    difficulty: Difficulty,
    obs: &Observation,
    belief: &Belief,
    claimant: u8,
    role: Option<Role>,
    rng: &mut Rng,
) -> Command {
    let Some(role) = role else {
        return Command::Pass;
    };
    if belief.remaining_of(role) == 0 {
        return Command::Challenge;
    }
    let p = belief.prob_holds(obs, claimant, role);
    let my_live = obs.players[obs.viewer as usize].live;
    let their_live = obs.players[claimant as usize].live;
    let mut threshold = match difficulty {
        Difficulty::Casual => 0.16,
        Difficulty::Tactical => 0.32,
        Difficulty::Shark => 0.36,
    };
    if my_live == 1 {
        threshold *= 0.45;
    }
    if their_live == 1 {
        threshold += 0.08;
    }
    if role == Role::Contessa && obs.players[claimant as usize].live == 1 {
        threshold += 0.20;
    }
    if matches!(role, Role::Captain | Role::Ambassador)
        && obs.log.iter().rev().take(8).any(|e| {
            matches!(e, coup_table::PublicEvent::Block { player, role: blocked } if *player == claimant && *blocked == role)
        })
    {
        threshold += 0.22;
    }
    if p < threshold {
        return Command::Challenge;
    }
    if difficulty == Difficulty::Casual && rng.gen_f64() < 0.08 {
        return Command::Challenge;
    }
    Command::Pass
}

fn pick_block(
    difficulty: Difficulty,
    obs: &Observation,
    belief: &Belief,
    _actor: u8,
    action: Action,
    rng: &mut Rng,
) -> Command {
    let me = obs.viewer;
    let my_live = obs.players[me as usize].live;
    match action {
        Action::Assassinate { target } if target == me => {
            if belief.holds(Role::Contessa) {
                return Command::Block(Role::Contessa);
            }
            let bluff = match difficulty {
                Difficulty::Casual => my_live == 1 && rng.gen_f64() < 0.35,
                Difficulty::Tactical => my_live == 1 && rng.gen_f64() < 0.62,
                Difficulty::Shark => my_live == 1 || rng.gen_f64() < 0.12,
            };
            if bluff {
                Command::Block(Role::Contessa)
            } else {
                Command::Pass
            }
        }
        Action::Steal { target } if target == me => {
            if belief.holds(Role::Captain) {
                return Command::Block(Role::Captain);
            }
            if belief.holds(Role::Ambassador) {
                return Command::Block(Role::Ambassador);
            }
            let bluff = match difficulty {
                Difficulty::Casual => 0.10,
                Difficulty::Tactical => 0.28,
                Difficulty::Shark => 0.22,
            };
            if rng.gen_f64() < bluff {
                Command::Block(Role::Captain)
            } else {
                Command::Pass
            }
        }
        Action::ForeignAid => {
            if belief.holds(Role::Duke) {
                return Command::Block(Role::Duke);
            }
            let bluff = match difficulty {
                Difficulty::Casual => 0.04,
                Difficulty::Tactical => 0.10,
                Difficulty::Shark => 0.08,
            };
            if rng.gen_f64() < bluff {
                Command::Block(Role::Duke)
            } else {
                Command::Pass
            }
        }
        _ => Command::Pass,
    }
}

fn pick_prove(obs: &Observation, role: Role) -> Command {
    for cmd in &obs.legal {
        if let Command::Prove { slot } = *cmd {
            if obs.own_cards.get(slot as usize) == Some(&role) {
                return *cmd;
            }
        }
    }
    Command::Concede
}

fn pick_reveal(obs: &Observation, belief: &Belief) -> Command {
    let mut best = obs.legal[0];
    let mut best_score = i32::MIN;
    for cmd in &obs.legal {
        if let Command::Reveal { slot } = *cmd {
            let role = obs.own_cards[slot as usize];
            let score = keep_value(role, obs, belief);
            // Reveal the lower-value card, so score the revealed card negatively.
            let reveal_score = -score;
            if reveal_score > best_score {
                best_score = reveal_score;
                best = *cmd;
            }
        }
    }
    best
}

fn pick_exchange(obs: &Observation) -> Command {
    let pool = obs.exchange_pool.as_ref().expect("exchange pool");
    let mut best = obs.legal[0];
    let mut best_score = i32::MIN;
    for cmd in &obs.legal {
        if let Command::ExchangeReturn { a, b } = *cmd {
            let mut score = 0;
            for (i, card) in pool.iter().enumerate() {
                if i as u8 != a && i as u8 != b {
                    score += role_value(*card);
                }
            }
            if score > best_score {
                best_score = score;
                best = *cmd;
            }
        }
    }
    best
}

fn keep_value(role: Role, obs: &Observation, belief: &Belief) -> i32 {
    let mut v = role_value(role);
    if obs.living_count() == 2 && role == Role::Contessa {
        v += 3;
    }
    if belief.holds(Role::Duke) && role == Role::Duke {
        v += 1;
    }
    v
}

fn role_value(role: Role) -> i32 {
    match role {
        Role::Duke => 8,
        Role::Captain => 7,
        Role::Assassin => 6,
        Role::Contessa => 6,
        Role::Ambassador => 5,
    }
}

fn coup_best_target(obs: &Observation, belief: &Belief) -> Command {
    let t = weakest_opponent(obs)
        .or_else(|| richest_opponent(obs))
        .unwrap_or(0);
    let _ = belief;
    Command::Act(Action::Coup { target: t })
}

fn recent_steal_block(obs: &Observation, target: u8) -> bool {
    obs.log.iter().rev().take(10).any(|e| {
        matches!(
            e,
            coup_table::PublicEvent::Block { player, role }
                if *player == target && matches!(role, Role::Captain | Role::Ambassador)
        )
    })
}

fn richest_opponent(obs: &Observation) -> Option<u8> {
    let mut best = None;
    let mut coins = 0u8;
    for p in 0..obs.n {
        if p != obs.viewer && obs.players[p as usize].alive {
            let c = obs.players[p as usize].coins;
            if best.is_none() || c > coins {
                best = Some(p);
                coins = c;
            }
        }
    }
    best
}

fn weakest_opponent(obs: &Observation) -> Option<u8> {
    let mut best = None;
    let mut live = 3u8;
    let mut coins = 255u8;
    for p in 0..obs.n {
        if p != obs.viewer && obs.players[p as usize].alive {
            let pl = &obs.players[p as usize];
            if best.is_none() || pl.live < live || (pl.live == live && pl.coins < coins) {
                best = Some(p);
                live = pl.live;
                coins = pl.coins;
            }
        }
    }
    best
}
