use crate::query::{get_player, legal_block_roles, matching_influence_indexes, other_living_ids};
use crate::types::{
    Card, Command, GameState, LegalMove, Phase, ASSASSINATE_COST, COUP_COST, MUST_COUP_COINS,
};

fn moves_for(player_id: &str, commands: Vec<Command>) -> Vec<LegalMove> {
    commands
        .into_iter()
        .map(|command| LegalMove {
            player_id: player_id.to_string(),
            command,
        })
        .collect()
}

fn action_commands(state: &GameState, actor_id: &str) -> Vec<Command> {
    let Some(actor) = get_player(state, actor_id) else {
        return Vec::new();
    };
    if !actor.alive() {
        return Vec::new();
    }
    let opponents = other_living_ids(state, actor_id);
    let mut coups = Vec::new();
    if actor.coins >= COUP_COST {
        for target in &opponents {
            coups.push(Command::Coup {
                target: target.clone(),
            });
        }
    }
    if actor.coins >= MUST_COUP_COINS {
        return coups;
    }
    let mut commands = vec![
        Command::Income,
        Command::ForeignAid,
        Command::Tax,
        Command::Exchange,
    ];
    commands.extend(coups);
    if actor.coins >= ASSASSINATE_COST {
        for target in &opponents {
            commands.push(Command::Assassinate {
                target: target.clone(),
            });
        }
    }
    for target in &opponents {
        commands.push(Command::Steal {
            target: target.clone(),
        });
    }
    commands
}

fn pair_returns(cards: &[Card]) -> Vec<Command> {
    let mut commands = Vec::new();
    for i in 0..cards.len() {
        for j in (i + 1)..cards.len() {
            commands.push(Command::ReturnCards {
                card_ids: [cards[i].id.clone(), cards[j].id.clone()],
            });
        }
    }
    commands
}

pub fn legal_moves(state: &GameState) -> Vec<LegalMove> {
    match &state.phase {
        Phase::GameOver { .. } => Vec::new(),
        Phase::AwaitAction { actor } => moves_for(actor, action_commands(state, actor)),
        Phase::AwaitActionChallenge { pending, .. } | Phase::AwaitBlockChallenge { pending, .. } => {
            pending
                .iter()
                .flat_map(|player_id| moves_for(player_id, vec![Command::Challenge, Command::Pass]))
                .collect()
        }
        Phase::AwaitBlock { action, pending, .. } => pending
            .iter()
            .flat_map(|player_id| {
                let mut commands = vec![Command::Pass];
                for role in legal_block_roles(action) {
                    commands.push(Command::Block { role: *role });
                }
                moves_for(player_id, commands)
            })
            .collect(),
        Phase::AwaitProve {
            claimant,
            claimed_role,
            ..
        } => {
            let Some(player) = get_player(state, claimant) else {
                return Vec::new();
            };
            let mut commands = vec![Command::Concede];
            for influence_index in matching_influence_indexes(player, *claimed_role) {
                commands.push(Command::Prove { influence_index });
            }
            moves_for(claimant, commands)
        }
        Phase::AwaitLoseInfluence { player, .. } => {
            let Some(target) = get_player(state, player) else {
                return Vec::new();
            };
            let commands = (0..target.influences.len())
                .map(|influence_index| Command::Reveal { influence_index })
                .collect();
            moves_for(player, commands)
        }
        Phase::AwaitExchange { actor, drawn } => {
            let Some(player) = get_player(state, actor) else {
                return Vec::new();
            };
            let mut pool = player.influences.clone();
            pool.extend(drawn.iter().cloned());
            moves_for(actor, pair_returns(&pool))
        }
    }
}

pub fn legal_moves_for_player(state: &GameState, player_id: &str) -> Vec<Command> {
    legal_moves(state)
        .into_iter()
        .filter(|mv| mv.player_id == player_id)
        .map(|mv| mv.command)
        .collect()
}

pub fn has_legal_move(state: &GameState) -> bool {
    !legal_moves(state).is_empty()
}
