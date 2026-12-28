//! Legal command set L(s) = { (p, c) | δ(s, p, c) is defined }.
//!
//! Enumerated from the phase predicates, independently of the engine.

use crate::predicates::{
    alive, block_roles, can_afford_assassinate, can_afford_coup, living_except, matching_indexes,
    must_coup, player,
};
use coup_obs::{Command, GameState, LegalMove, Phase};

fn moves_for(player_id: coup_obs::PlayerId, commands: Vec<Command>) -> Vec<LegalMove> {
    commands
        .into_iter()
        .map(|command| LegalMove { player_id, command })
        .collect()
}

fn action_commands(state: &GameState, actor: coup_obs::PlayerId) -> Vec<Command> {
    if !alive(state, actor) {
        return Vec::new();
    }
    let opponents = living_except(state, actor);
    let mut coups = Vec::new();
    if can_afford_coup(state, actor) {
        for target in &opponents {
            coups.push(Command::Coup { target: *target });
        }
    }
    if must_coup(state, actor) {
        return coups;
    }
    let mut commands = vec![
        Command::Income,
        Command::ForeignAid,
        Command::Tax,
        Command::Exchange,
    ];
    commands.extend(coups);
    if can_afford_assassinate(state, actor) {
        for target in &opponents {
            commands.push(Command::Assassinate { target: *target });
        }
    }
    for target in &opponents {
        commands.push(Command::Steal { target: *target });
    }
    commands
}

fn pair_returns(cards: &[coup_obs::Card]) -> Vec<Command> {
    let mut commands = Vec::new();
    for i in 0..cards.len() {
        for j in (i + 1)..cards.len() {
            commands.push(Command::ReturnCards {
                card_ids: [cards[i].id, cards[j].id],
            });
        }
    }
    commands
}

pub fn legal_moves(state: &GameState) -> Vec<LegalMove> {
    match &state.phase {
        Phase::GameOver { .. } => Vec::new(),
        Phase::AwaitAction { actor } => moves_for(*actor, action_commands(state, *actor)),
        Phase::AwaitActionChallenge { pending, .. }
        | Phase::AwaitBlockChallenge { pending, .. } => pending
            .iter()
            .flat_map(|player_id| moves_for(*player_id, vec![Command::Challenge, Command::Pass]))
            .collect(),
        Phase::AwaitBlock {
            action, pending, ..
        } => {
            let roles = block_roles(action.kind());
            pending
                .iter()
                .flat_map(|player_id| {
                    let mut commands = vec![Command::Pass];
                    for role in roles {
                        commands.push(Command::Block { role: *role });
                    }
                    moves_for(*player_id, commands)
                })
                .collect()
        }
        Phase::AwaitProve {
            claimant,
            claimed_role,
            ..
        } => {
            let mut commands = vec![Command::Concede];
            for influence_index in matching_indexes(state, *claimant, *claimed_role) {
                commands.push(Command::Prove { influence_index });
            }
            moves_for(*claimant, commands)
        }
        Phase::AwaitLoseInfluence { player: loser, .. } => {
            let commands = player(state, *loser)
                .map(|p| {
                    (0..p.influences.len())
                        .map(|influence_index| Command::Reveal { influence_index })
                        .collect()
                })
                .unwrap_or_default();
            moves_for(*loser, commands)
        }
        Phase::AwaitExchange { actor, drawn } => {
            let mut pool = player(state, *actor)
                .map(|p| p.influences.clone())
                .unwrap_or_default();
            pool.extend(drawn.iter().copied());
            moves_for(*actor, pair_returns(&pool))
        }
    }
}
