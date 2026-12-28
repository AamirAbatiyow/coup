use super::types::*;

pub fn legal_commands(game: &Game, seat: usize) -> Vec<Command> {
    if seat >= game.players.len() || !game.players[seat].alive() {
        return Vec::new();
    }
    match &game.phase {
        Phase::AwaitingAction { actor } if *actor == seat => action_commands(game, seat),
        Phase::AwaitingActionChallenge { pending, .. }
        | Phase::AwaitingBlockChallenge { pending, .. } => {
            if pending.contains(&seat) {
                vec![Command::Challenge, Command::Pass]
            } else {
                Vec::new()
            }
        }
        Phase::AwaitingBlock {
            action, pending, ..
        } => {
            if !pending.contains(&seat) {
                return Vec::new();
            }
            let mut cmds = vec![Command::Pass];
            match action {
                Action::ForeignAid => cmds.push(Command::Block { role: Role::Duke }),
                Action::Assassinate { .. } => cmds.push(Command::Block {
                    role: Role::Contessa,
                }),
                Action::Steal { .. } => {
                    cmds.push(Command::Block {
                        role: Role::Captain,
                    });
                    cmds.push(Command::Block {
                        role: Role::Ambassador,
                    });
                }
                _ => {}
            }
            cmds
        }
        Phase::AwaitingProve { claimant, role, .. } if *claimant == seat => {
            let mut cmds = vec![Command::Concede];
            for (i, held) in game.players[seat].hidden.iter().enumerate() {
                if held == role {
                    cmds.push(Command::Prove { hidden_index: i });
                }
            }
            cmds
        }
        Phase::AwaitingInfluenceLoss { player, .. } if *player == seat => game.players[seat]
            .hidden
            .iter()
            .enumerate()
            .map(|(i, _)| Command::Reveal { hidden_index: i })
            .collect(),
        Phase::AwaitingExchange { player, drawn } if *player == seat => {
            exchange_keeps(game.players[seat].hidden.len(), drawn.len())
        }
        _ => Vec::new(),
    }
}

fn action_commands(game: &Game, seat: usize) -> Vec<Command> {
    let coins = game.players[seat].coins;
    let targets: Vec<usize> = game.living().into_iter().filter(|i| *i != seat).collect();
    if coins >= 10 {
        return targets
            .into_iter()
            .map(|target| Command::Coup { target })
            .collect();
    }
    let mut cmds = vec![
        Command::Income,
        Command::ForeignAid,
        Command::Tax,
        Command::Exchange,
    ];
    if coins >= 7 {
        for target in &targets {
            cmds.push(Command::Coup { target: *target });
        }
    }
    if coins >= 3 {
        for target in &targets {
            cmds.push(Command::Assassinate { target: *target });
        }
    }
    for target in targets {
        cmds.push(Command::Steal { target });
    }
    cmds
}

fn exchange_keeps(hidden: usize, drawn: usize) -> Vec<Command> {
    let pool = hidden + drawn;
    let mut out = Vec::new();
    choose(pool, hidden, 0, &mut Vec::new(), &mut out);
    out
}

fn choose(pool: usize, need: usize, start: usize, cur: &mut Vec<usize>, out: &mut Vec<Command>) {
    if cur.len() == need {
        out.push(Command::Keep {
            indices: cur.clone(),
        });
        return;
    }
    for i in start..pool {
        cur.push(i);
        choose(pool, need, i + 1, cur, out);
        cur.pop();
    }
}
