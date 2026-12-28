use crate::engine::{legal_commands, Command, Game, Phase, Role};
use rand::rngs::StdRng;
use rand::Rng;
use rand::SeedableRng;

pub fn choose(game: &Game, seat: usize, salt: u64) -> Option<Command> {
    let mut legal = legal_commands(game, seat);
    if legal.is_empty() {
        return None;
    }
    match &game.phase {
        Phase::AwaitingAction { .. } => Some(pick_action(game, seat, &legal)),
        Phase::AwaitingProve { .. } => {
            if let Some(prove) = legal.iter().find(|c| matches!(c, Command::Prove { .. })) {
                Some(prove.clone())
            } else {
                Some(Command::Concede)
            }
        }
        Phase::AwaitingInfluenceLoss { .. } => Some(legal.remove(0)),
        Phase::AwaitingExchange { .. } => Some(pick_keep(game, seat, &legal)),
        Phase::AwaitingActionChallenge { actor, action, .. } => Some(pick_challenge(
            game,
            seat,
            *actor,
            action.actor_claim(),
            salt,
        )),
        Phase::AwaitingBlock { action, .. } => Some(pick_block(game, seat, action, &legal, salt)),
        Phase::AwaitingBlockChallenge { block, .. } => Some(pick_challenge(
            game,
            seat,
            block.player,
            Some(block.role),
            salt,
        )),
        Phase::GameOver { .. } => None,
    }
}

fn pick_action(game: &Game, seat: usize, legal: &[Command]) -> Command {
    let coins = game.players[seat].coins;
    if coins >= 10 {
        return coup_richest(game, seat, legal);
    }
    if coins >= 7 {
        if let Some(cmd) = legal.iter().find(|c| matches!(c, Command::Coup { .. })) {
            if coins >= 8 {
                return coup_richest(game, seat, legal);
            }
            let _ = cmd;
        }
    }
    if game.players[seat].hidden.contains(&Role::Duke) {
        return Command::Tax;
    }
    if coins >= 3 && game.players[seat].hidden.contains(&Role::Assassin) {
        if let Some(target) = richest_opponent(game, seat) {
            return Command::Assassinate { target };
        }
    }
    if game.players[seat].hidden.contains(&Role::Captain) {
        if let Some(target) = richest_opponent(game, seat) {
            if game.players[target].coins > 0 {
                return Command::Steal { target };
            }
        }
    }
    if game.players[seat].hidden.contains(&Role::Ambassador) {
        return Command::Exchange;
    }
    if coins >= 7 {
        return coup_richest(game, seat, legal);
    }
    Command::Income
}

fn coup_richest(game: &Game, seat: usize, legal: &[Command]) -> Command {
    let target = richest_opponent(game, seat).unwrap_or(0);
    legal
        .iter()
        .find(|c| matches!(c, Command::Coup { target: t } if *t == target))
        .cloned()
        .unwrap_or(Command::Coup { target })
}

fn richest_opponent(game: &Game, seat: usize) -> Option<usize> {
    game.living()
        .into_iter()
        .filter(|i| *i != seat)
        .max_by_key(|i| (game.players[*i].hidden.len(), game.players[*i].coins))
}

fn pick_challenge(
    game: &Game,
    seat: usize,
    claimant: usize,
    claim: Option<Role>,
    salt: u64,
) -> Command {
    let Some(role) = claim else {
        return Command::Pass;
    };
    let seen = game.players[seat]
        .hidden
        .iter()
        .chain(game.players.iter().flat_map(|p| p.revealed.iter()))
        .filter(|r| **r == role)
        .count();
    if seen >= 3 {
        return Command::Challenge;
    }
    let mut rng = StdRng::seed_from_u64(salt ^ (seat as u64) << 8 ^ claimant as u64);
    if chance(&mut rng, 0.18) {
        Command::Challenge
    } else {
        Command::Pass
    }
}

fn pick_block(
    game: &Game,
    seat: usize,
    action: &crate::engine::Action,
    legal: &[Command],
    salt: u64,
) -> Command {
    let held = &game.players[seat].hidden;
    let wanted = match action {
        crate::engine::Action::ForeignAid if held.contains(&Role::Duke) => Some(Role::Duke),
        crate::engine::Action::Assassinate { .. } if held.contains(&Role::Contessa) => {
            Some(Role::Contessa)
        }
        crate::engine::Action::Steal { .. } if held.contains(&Role::Captain) => Some(Role::Captain),
        crate::engine::Action::Steal { .. } if held.contains(&Role::Ambassador) => {
            Some(Role::Ambassador)
        }
        _ => None,
    };
    if let Some(role) = wanted {
        return Command::Block { role };
    }
    let mut rng = StdRng::seed_from_u64(salt ^ 0x51);
    let blocks: Vec<_> = legal
        .iter()
        .filter(|c| matches!(c, Command::Block { .. }))
        .cloned()
        .collect();
    if !blocks.is_empty() && chance(&mut rng, 0.12) {
        blocks[0].clone()
    } else {
        Command::Pass
    }
}

fn pick_keep(game: &Game, seat: usize, legal: &[Command]) -> Command {
    let Phase::AwaitingExchange { drawn, .. } = &game.phase else {
        return legal[0].clone();
    };
    let mut pool = game.players[seat].hidden.clone();
    pool.extend(drawn);
    let rank = |role: Role| match role {
        Role::Duke => 0,
        Role::Captain => 1,
        Role::Assassin => 2,
        Role::Ambassador => 3,
        Role::Contessa => 4,
    };
    let mut order: Vec<usize> = (0..pool.len()).collect();
    order.sort_by_key(|i| rank(pool[*i]));
    let mut keep: Vec<usize> = order
        .into_iter()
        .take(game.players[seat].hidden.len())
        .collect();
    keep.sort();
    Command::Keep { indices: keep }
}

fn chance(rng: &mut StdRng, p: f64) -> bool {
    rng.gen::<f64>() < p
}
