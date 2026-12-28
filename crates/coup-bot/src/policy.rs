use crate::belief::Belief;
use crate::search::ismcts;
use coup_engine::{Command, Phase, ProjectedCard, ProjectedPhase, ProjectedState, Role};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Difficulty {
    Casual,
    Tactical,
    Shark,
}

impl Difficulty {
    pub fn parse(value: &str) -> Option<Self> {
        match value.to_ascii_lowercase().as_str() {
            "casual" => Some(Self::Casual),
            "tactical" => Some(Self::Tactical),
            "shark" => Some(Self::Shark),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Casual => "Casual",
            Self::Tactical => "Tactical",
            Self::Shark => "Shark",
        }
    }

    pub fn cycle(index: usize) -> Self {
        match index % 3 {
            0 => Self::Casual,
            1 => Self::Tactical,
            _ => Self::Shark,
        }
    }
}

fn role_value(role: Role) -> i32 {
    match role {
        Role::Duke => 5,
        Role::Contessa => 4,
        Role::Captain => 3,
        Role::Assassin => 3,
        Role::Ambassador => 2,
    }
}

fn own_roles(view: &ProjectedState, viewer: &str) -> Vec<Role> {
    view.players
        .iter()
        .find(|player| player.id == viewer)
        .map(|player| {
            player
                .influences
                .iter()
                .filter_map(|card| match card {
                    ProjectedCard::Visible { role, .. } => Some(*role),
                    ProjectedCard::Hidden => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

fn holds(view: &ProjectedState, viewer: &str, role: Role) -> bool {
    own_roles(view, viewer).contains(&role)
}

fn coins(view: &ProjectedState, id: &str) -> i32 {
    view.players
        .iter()
        .find(|player| player.id == id)
        .map(|player| player.coins)
        .unwrap_or(0)
}

fn influence(view: &ProjectedState, id: &str) -> usize {
    view.players
        .iter()
        .find(|player| player.id == id)
        .map(|player| player.influence_count)
        .unwrap_or(0)
}

fn next_f64(seed: &mut u64) -> f64 {
    *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
    ((*seed >> 33) as f64) / (u32::MAX as f64)
}

fn score_action(
    view: &ProjectedState,
    viewer: &str,
    command: &Command,
    difficulty: Difficulty,
    belief: &Belief,
) -> i32 {
    match command {
        Command::Coup { target } => {
            50 + (2i32 - influence(view, target) as i32) * 20 + coins(view, target)
        }
        Command::Assassinate { target } => {
            let honest = if holds(view, viewer, Role::Assassin) {
                18
            } else if difficulty == Difficulty::Casual {
                2
            } else {
                6
            };
            honest + (2i32 - influence(view, target) as i32) * 12
        }
        Command::Tax => {
            if holds(view, viewer, Role::Duke) {
                28
            } else if difficulty == Difficulty::Casual {
                8
            } else {
                14
            }
        }
        Command::Steal { target } => {
            let honest = if holds(view, viewer, Role::Captain) {
                16
            } else {
                6
            };
            honest + coins(view, target).min(2) * 4
        }
        Command::Exchange => {
            if holds(view, viewer, Role::Ambassador) {
                14
            } else {
                5
            }
        }
        Command::ForeignAid => 11,
        Command::Income => {
            if coins(view, viewer) < 3 {
                10
            } else {
                7
            }
        }
        _ => {
            let _ = belief;
            0
        }
    }
}

fn claim_role(view: &ProjectedState) -> Option<Role> {
    match &view.phase {
        ProjectedPhase::Public(Phase::AwaitActionChallenge { claimed_role, .. })
        | ProjectedPhase::Public(Phase::AwaitBlockChallenge { claimed_role, .. }) => {
            Some(*claimed_role)
        }
        _ => None,
    }
}

fn choose_challenge_or_pass(
    view: &ProjectedState,
    viewer: &str,
    legal: &[Command],
    difficulty: Difficulty,
    belief: &Belief,
    seed: &mut u64,
) -> Command {
    let challenge = legal.iter().find(|command| matches!(command, Command::Challenge));
    let pass = legal
        .iter()
        .find(|command| matches!(command, Command::Pass))
        .cloned()
        .unwrap_or_else(|| legal[0].clone());
    let Some(challenge) = challenge.cloned() else {
        return pass;
    };
    let Some(claim) = claim_role(view) else {
        return pass;
    };
    if belief.unknown_copies(claim) == 0 && !holds(view, viewer, claim) {
        return challenge;
    }
    let desperate = matches!(
        &view.phase,
        ProjectedPhase::Public(Phase::AwaitActionChallenge { action, .. })
            if matches!(action, coup_engine::Action::Assassinate { target } if target == viewer)
    ) && influence(view, viewer) == 1;
    let bluff_rate = match difficulty {
        Difficulty::Casual => 0.10,
        Difficulty::Tactical => 0.22,
        Difficulty::Shark => 0.28,
    };
    if desperate && next_f64(seed) < 0.55 {
        return challenge;
    }
    if belief.unknown_copies(claim) <= 1 && next_f64(seed) < 0.35 + bluff_rate {
        return challenge;
    }
    if next_f64(seed) < bluff_rate {
        return challenge;
    }
    pass
}

fn choose_block(
    view: &ProjectedState,
    viewer: &str,
    legal: &[Command],
    difficulty: Difficulty,
    seed: &mut u64,
) -> Command {
    let blocks: Vec<Command> = legal
        .iter()
        .filter(|command| matches!(command, Command::Block { .. }))
        .cloned()
        .collect();
    let pass = legal
        .iter()
        .find(|command| matches!(command, Command::Pass))
        .cloned()
        .unwrap_or_else(|| legal[0].clone());
    if let Some(honest) = blocks.iter().find(|command| match command {
        Command::Block { role } => holds(view, viewer, *role),
        _ => false,
    }) {
        return honest.clone();
    }
    let desperate = matches!(
        &view.phase,
        ProjectedPhase::Public(Phase::AwaitBlock { action, .. })
            if matches!(action, coup_engine::Action::Assassinate { .. })
    ) && influence(view, viewer) == 1;
    let bluff = match difficulty {
        Difficulty::Casual => 0.12,
        Difficulty::Tactical => 0.22,
        Difficulty::Shark => 0.30,
    };
    if !blocks.is_empty() && (desperate || next_f64(seed) < bluff) {
        let index = (next_f64(seed) * blocks.len() as f64).floor() as usize;
        return blocks[index.min(blocks.len() - 1)].clone();
    }
    pass
}

fn choose_reveal(view: &ProjectedState, viewer: &str, legal: &[Command]) -> Command {
    let roles = own_roles(view, viewer);
    let mut best = legal[0].clone();
    let mut best_value = i32::MAX;
    for command in legal {
        if let Command::Reveal { influence_index } = command {
            let value = roles
                .get(*influence_index)
                .copied()
                .map(role_value)
                .unwrap_or(0);
            if value < best_value {
                best_value = value;
                best = command.clone();
            }
        }
    }
    best
}

fn choose_return(view: &ProjectedState, viewer: &str, legal: &[Command]) -> Command {
    let mut pool_ids = Vec::new();
    let mut pool_roles = Vec::new();
    if let Some(player) = view.players.iter().find(|player| player.id == viewer) {
        for card in &player.influences {
            if let ProjectedCard::Visible { id, role } = card {
                pool_ids.push(id.clone());
                pool_roles.push(*role);
            }
        }
    }
    if let ProjectedPhase::Exchange { drawn, actor, .. } = &view.phase {
        if actor == viewer {
            for card in drawn {
                if let ProjectedCard::Visible { id, role } = card {
                    pool_ids.push(id.clone());
                    pool_roles.push(*role);
                }
            }
        }
    }
    let mut best = legal[0].clone();
    let mut best_score = i32::MIN;
    for command in legal {
        if let Command::ReturnCards { card_ids } = command {
            let mut score = 0;
            for (id, role) in pool_ids.iter().zip(pool_roles.iter()) {
                if id != &card_ids[0] && id != &card_ids[1] {
                    score += role_value(*role);
                }
            }
            if score > best_score {
                best_score = score;
                best = command.clone();
            }
        }
    }
    best
}

pub fn heuristic(
    difficulty: Difficulty,
    view: &ProjectedState,
    viewer: &str,
    legal: &[Command],
    seed: u64,
) -> Command {
    let mut seed = seed;
    let belief = Belief::from_view(view, viewer);
    match &view.phase {
        ProjectedPhase::Public(Phase::AwaitAction { .. }) => {
            let mut ranked = legal.to_vec();
            ranked.sort_by_key(|command| -score_action(view, viewer, command, difficulty, &belief));
            let top = ranked[0].clone();
            if ranked.len() > 1 && difficulty == Difficulty::Casual && next_f64(&mut seed) < 0.25 {
                ranked[1].clone()
            } else {
                top
            }
        }
        ProjectedPhase::Public(Phase::AwaitActionChallenge { .. })
        | ProjectedPhase::Public(Phase::AwaitBlockChallenge { .. }) => {
            choose_challenge_or_pass(view, viewer, legal, difficulty, &belief, &mut seed)
        }
        ProjectedPhase::Public(Phase::AwaitBlock { .. }) => {
            choose_block(view, viewer, legal, difficulty, &mut seed)
        }
        ProjectedPhase::Public(Phase::AwaitProve { .. }) => legal
            .iter()
            .find(|command| matches!(command, Command::Prove { .. }))
            .cloned()
            .unwrap_or_else(|| {
                legal
                    .iter()
                    .find(|command| matches!(command, Command::Concede))
                    .cloned()
                    .unwrap_or_else(|| legal[0].clone())
            }),
        ProjectedPhase::Public(Phase::AwaitLoseInfluence { .. }) => {
            choose_reveal(view, viewer, legal)
        }
        ProjectedPhase::Exchange { .. } => choose_return(view, viewer, legal),
        ProjectedPhase::Public(Phase::GameOver { .. }) => legal[0].clone(),
        ProjectedPhase::Public(_) => legal[0].clone(),
    }
}

pub fn choose(
    difficulty: Difficulty,
    view: &ProjectedState,
    viewer: &str,
    legal: &[Command],
    seed: u64,
) -> Command {
    if legal.is_empty() {
        return Command::Income;
    }
    match difficulty {
        Difficulty::Casual | Difficulty::Tactical => heuristic(difficulty, view, viewer, legal, seed),
        Difficulty::Shark => ismcts(view, viewer, legal, seed),
    }
}

pub fn timeout_command(legal: &[Command]) -> Option<Command> {
    legal
        .iter()
        .find(|command| matches!(command, Command::Pass))
        .cloned()
        .or_else(|| {
            legal
                .iter()
                .find(|command| matches!(command, Command::Prove { .. }))
                .cloned()
        })
        .or_else(|| {
            legal
                .iter()
                .find(|command| matches!(command, Command::Concede))
                .cloned()
        })
        .or_else(|| {
            legal
                .iter()
                .find(|command| matches!(command, Command::Reveal { .. }))
                .cloned()
        })
        .or_else(|| {
            legal
                .iter()
                .find(|command| matches!(command, Command::ReturnCards { .. }))
                .cloned()
        })
        .or_else(|| {
            legal
                .iter()
                .find(|command| matches!(command, Command::Income))
                .cloned()
        })
        .or_else(|| {
            legal
                .iter()
                .find(|command| matches!(command, Command::Coup { .. }))
                .cloned()
        })
        .or_else(|| legal.first().cloned())
}
