use crate::belief::Belief;
use crate::policy::{heuristic, Difficulty};
use coup_engine::{
    apply, create_rng, legal_moves_for_player, ApplyResult, Card, Command, GameState, Phase,
    PlayerState, ProjectedCard, ProjectedPhase, ProjectedState, Role,
};

fn next_u64(seed: &mut u64) -> u64 {
    *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
    *seed
}

fn next_f64(seed: &mut u64) -> f64 {
    (next_u64(seed) >> 11) as f64 / ((1u64 << 53) as f64)
}

fn own_cards(view: &ProjectedState, viewer: &str) -> Vec<Card> {
    view.players
        .iter()
        .find(|player| player.id == viewer)
        .map(|player| {
            player
                .influences
                .iter()
                .filter_map(|card| match card {
                    ProjectedCard::Visible { id, role } => Some(Card {
                        id: id.clone(),
                        role: *role,
                    }),
                    ProjectedCard::Hidden => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

fn determinize(view: &ProjectedState, viewer: &str, belief: &Belief, seed: &mut u64) -> Option<GameState> {
    let mut hidden_needed = 0usize;
    for player in &view.players {
        if player.id != viewer {
            hidden_needed += player.influence_count;
        }
    }
    hidden_needed += view.deck_count;
    if let ProjectedPhase::Exchange { actor, drawn_count, .. } = &view.phase {
        if actor != viewer {
            hidden_needed += drawn_count;
        }
    }
    let mut rng = || next_f64(seed);
    let mut sampled = belief.sample_hidden_roles(hidden_needed, &mut rng);
    if sampled.len() < hidden_needed {
        while sampled.len() < hidden_needed {
            sampled.push(Role::Duke);
        }
    }
    let mut cursor = 0usize;
    let mut next_id = 1000usize;
    let mut take = |n: usize, sampled: &mut Vec<Role>, cursor: &mut usize| {
        let mut cards = Vec::new();
        for _ in 0..n {
            let role = sampled.get(*cursor).copied().unwrap_or(Role::Contessa);
            *cursor += 1;
            cards.push(Card {
                id: format!("hid-{next_id}"),
                role,
            });
            next_id += 1;
        }
        cards
    };

    let mut players = Vec::new();
    for player in &view.players {
        let influences = if player.id == viewer {
            own_cards(view, viewer)
        } else {
            take(player.influence_count, &mut sampled, &mut cursor)
        };
        players.push(PlayerState {
            id: player.id.clone(),
            coins: player.coins,
            influences,
            revealed: player
                .revealed
                .iter()
                .map(|card| Card {
                    id: card.id.clone(),
                    role: card.role,
                })
                .collect(),
        });
    }
    let deck = take(view.deck_count, &mut sampled, &mut cursor);
    let phase = match &view.phase {
        ProjectedPhase::Public(phase) => phase.clone(),
        ProjectedPhase::Exchange {
            actor,
            drawn,
            drawn_count,
        } => {
            let drawn_cards = if actor == viewer {
                drawn
                    .iter()
                    .filter_map(|card| match card {
                        ProjectedCard::Visible { id, role } => Some(Card {
                            id: id.clone(),
                            role: *role,
                        }),
                        ProjectedCard::Hidden => None,
                    })
                    .collect()
            } else {
                take(*drawn_count, &mut sampled, &mut cursor)
            };
            Phase::AwaitExchange {
                actor: actor.clone(),
                drawn: drawn_cards,
            }
        }
    };
    Some(GameState {
        players,
        deck,
        treasury: view.treasury,
        bank: view.bank,
        phase,
        actor: view.actor.clone(),
        turn: view.turn,
    })
}

fn evaluate(state: &GameState, viewer: &str) -> f64 {
    if let Phase::GameOver { winner } = &state.phase {
        return if winner == viewer { 1.0 } else { 0.0 };
    }
    let me = state.players.iter().find(|player| player.id == viewer);
    let Some(me) = me else {
        return 0.0;
    };
    if !me.alive() {
        return 0.05;
    }
    let influence = me.influences.len() as f64;
    let coins = me.coins as f64;
    let rivals: f64 = state
        .players
        .iter()
        .filter(|player| player.id != viewer)
        .map(|player| player.influences.len() as f64)
        .sum();
    0.35 + influence * 0.18 + coins * 0.01 - rivals * 0.04
}

fn rollout(mut state: GameState, viewer: &str, seed: &mut u64, depth: u8) -> f64 {
    let mut rng = create_rng((next_u64(seed) & 0xffff_ffff) as u32);
    for _ in 0..depth {
        if matches!(state.phase, Phase::GameOver { .. }) {
            break;
        }
        let movers: Vec<String> = coup_engine::legal_moves(&state)
            .into_iter()
            .map(|mv| mv.player_id)
            .collect();
        if movers.is_empty() {
            break;
        }
        let actor = movers[(next_f64(seed) * movers.len() as f64).floor() as usize % movers.len()]
            .clone();
        let view = coup_engine::project_state_for_player(&state, &actor);
        let legal = legal_moves_for_player(&state, &actor);
        if legal.is_empty() {
            break;
        }
        let command = heuristic(Difficulty::Tactical, &view, &actor, &legal, next_u64(seed));
        match apply(&state, &actor, &command, &mut rng) {
            ApplyResult::Ok(next) => state = next,
            ApplyResult::Err(_) => break,
        }
    }
    evaluate(&state, viewer)
}

pub fn ismcts(view: &ProjectedState, viewer: &str, legal: &[Command], seed: u64) -> Command {
    if legal.is_empty() {
        return Command::Income;
    }
    if matches!(
        view.phase,
        ProjectedPhase::Public(Phase::AwaitProve { .. })
            | ProjectedPhase::Public(Phase::AwaitLoseInfluence { .. })
            | ProjectedPhase::Exchange { .. }
    ) {
        return heuristic(Difficulty::Shark, view, viewer, legal, seed);
    }
    let fallback = heuristic(Difficulty::Tactical, view, viewer, legal, seed);
    let belief = Belief::from_view(view, viewer);
    let worlds = 6usize;
    let depth = 10u8;
    let mut totals = vec![0.0; legal.len()];
    let mut counts = vec![0u32; legal.len()];
    let mut seed = seed;
    for _ in 0..worlds {
        let Some(base) = determinize(view, viewer, &belief, &mut seed) else {
            continue;
        };
        for (index, command) in legal.iter().enumerate() {
            let mut rng = create_rng((next_u64(&mut seed) & 0xffff_ffff) as u32);
            if let ApplyResult::Ok(next) = apply(&base, viewer, command, &mut rng) {
                totals[index] += rollout(next, viewer, &mut seed, depth);
                counts[index] += 1;
            }
        }
    }
    let mut best = fallback;
    let mut best_score = f64::NEG_INFINITY;
    for (index, command) in legal.iter().enumerate() {
        if counts[index] == 0 {
            continue;
        }
        let score = totals[index] / counts[index] as f64;
        if score > best_score {
            best_score = score;
            best = command.clone();
        }
    }
    best
}
