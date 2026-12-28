use crate::query::{matching_influence_indexes, table_other_living_ids, table_player};
use crate::types::{
    legal_block_roles, Command, EngineError, ErrorCode, LegalMove, PlayerId, TablePhase, TableView,
    ASSASSINATE_COST, COUP_COST, MUST_COUP_COINS,
};

fn moves_for(player_id: &PlayerId, commands: Vec<Command>) -> Vec<LegalMove> {
    commands
        .into_iter()
        .map(|command| LegalMove {
            player_id: player_id.clone(),
            command,
        })
        .collect()
}

fn action_commands(view: &TableView, actor_id: &PlayerId) -> Vec<Command> {
    let Some(actor) = table_player(view, actor_id) else {
        return Vec::new();
    };
    if !actor.is_alive() {
        return Vec::new();
    }
    let opponents = table_other_living_ids(view, actor_id);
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
    for target in opponents {
        commands.push(Command::Steal { target });
    }
    commands
}

fn pair_returns(cards: &[crate::types::Card]) -> Vec<Command> {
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

pub fn legal_moves(view: &TableView) -> Result<Vec<LegalMove>, EngineError> {
    match &view.phase {
        TablePhase::GameOver { .. } => Ok(Vec::new()),
        TablePhase::AwaitAction { actor } => Ok(moves_for(actor, action_commands(view, actor))),
        TablePhase::AwaitActionChallenge { pending, .. }
        | TablePhase::AwaitBlockChallenge { pending, .. } => {
            let commands = vec![Command::Challenge, Command::Pass];
            Ok(pending
                .iter()
                .flat_map(|player_id| moves_for(player_id, commands.clone()))
                .collect())
        }
        TablePhase::AwaitBlock {
            action, pending, ..
        } => {
            let roles = legal_block_roles(action);
            Ok(pending
                .iter()
                .flat_map(|player_id| {
                    let mut commands = vec![Command::Pass];
                    for role in roles {
                        commands.push(Command::Block { role: *role });
                    }
                    moves_for(player_id, commands)
                })
                .collect())
        }
        TablePhase::AwaitProve {
            claimant,
            claimed_role,
            ..
        } => {
            let Some(player) = table_player(view, claimant) else {
                return Ok(Vec::new());
            };
            let Some(influences) = &player.influences else {
                return Err(EngineError::new(
                    ErrorCode::HiddenInfluences,
                    "prove requires the claimant's visible influences",
                ));
            };
            let mut commands = vec![Command::Concede];
            for influence_index in matching_influence_indexes(influences, *claimed_role) {
                commands.push(Command::Prove { influence_index });
            }
            Ok(moves_for(claimant, commands))
        }
        TablePhase::AwaitLoseInfluence { player, .. } => {
            let Some(target) = table_player(view, player) else {
                return Ok(Vec::new());
            };
            let Some(influences) = &target.influences else {
                return Err(EngineError::new(
                    ErrorCode::HiddenInfluences,
                    "reveal requires the losing player's visible influences",
                ));
            };
            let commands = (0..influences.len())
                .map(|influence_index| Command::Reveal { influence_index })
                .collect();
            Ok(moves_for(player, commands))
        }
        TablePhase::AwaitExchange { actor, drawn, .. } => {
            let Some(player) = table_player(view, actor) else {
                return Ok(Vec::new());
            };
            let Some(influences) = &player.influences else {
                return Err(EngineError::new(
                    ErrorCode::HiddenInfluences,
                    "exchange requires the actor's visible influences",
                ));
            };
            let Some(drawn) = drawn else {
                return Err(EngineError::new(
                    ErrorCode::HiddenInfluences,
                    "exchange requires the actor's visible drawn cards",
                ));
            };
            let mut pool = influences.clone();
            pool.extend(drawn.iter().cloned());
            Ok(moves_for(actor, pair_returns(&pool)))
        }
    }
}

pub fn legal_moves_for_player(
    view: &TableView,
    player_id: &PlayerId,
) -> Result<Vec<Command>, EngineError> {
    Ok(legal_moves(view)?
        .into_iter()
        .filter(|mv| mv.player_id == *player_id)
        .map(|mv| mv.command)
        .collect())
}

pub fn commands_equal(left: &Command, right: &Command) -> bool {
    match (left, right) {
        (
            Command::ReturnCards { card_ids: left_ids },
            Command::ReturnCards {
                card_ids: right_ids,
            },
        ) => {
            let mut a = [left_ids[0].0.clone(), left_ids[1].0.clone()];
            let mut b = [right_ids[0].0.clone(), right_ids[1].0.clone()];
            a.sort();
            b.sort();
            a == b
        }
        _ => left == right,
    }
}

pub fn is_legal_command(
    view: &TableView,
    player_id: &PlayerId,
    command: &Command,
) -> Result<bool, EngineError> {
    Ok(legal_moves_for_player(view, player_id)?
        .iter()
        .any(|legal| commands_equal(legal, command)))
}
