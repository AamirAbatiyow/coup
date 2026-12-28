use coup_engine::{Action, Command, Game, Phase, PlayerId, Role};
use rand::Rng;

pub fn decide(game: &Game, player: PlayerId, rng: &mut impl Rng) -> Option<Command> {
    match &game.phase {
        Phase::AwaitAction { actor } if *actor == player => Some(choose_action(game, player, rng)),
        Phase::AwaitActionChallenge {
            pending,
            claim,
            actor,
            ..
        } if pending.contains(&player) => {
            let rich = game.players[actor.index()].coins >= 6;
            if (*claim == Role::Duke && rng.gen_bool(0.15)) || (rich && rng.gen_bool(0.2)) {
                Some(Command::Challenge)
            } else {
                Some(Command::Pass)
            }
        }
        Phase::AwaitProve {
            claimant, claim, ..
        } if *claimant == player => {
            let idx = game.players[player.index()]
                .cards
                .iter()
                .position(|c| !c.revealed && c.role == *claim);
            Some(match idx {
                Some(card_index) => Command::Prove { card_index },
                None => Command::Concede,
            })
        }
        Phase::AwaitBlock {
            pending, action, ..
        } if pending.contains(&player) => {
            let claim = match action {
                Action::ForeignAid => Role::Duke,
                Action::Steal { .. } => {
                    if holds(game, player, Role::Captain) {
                        Role::Captain
                    } else {
                        Role::Ambassador
                    }
                }
                Action::Assassinate { .. } => Role::Contessa,
                _ => return Some(Command::Pass),
            };
            if holds(game, player, claim) || rng.gen_bool(0.25) {
                Some(Command::Block { claim })
            } else {
                Some(Command::Pass)
            }
        }
        Phase::AwaitBlockChallenge { pending, .. } if pending.contains(&player) => {
            if rng.gen_bool(0.2) {
                Some(Command::Challenge)
            } else {
                Some(Command::Pass)
            }
        }
        Phase::AwaitLoseInfluence { player: p, .. } if *p == player => game.auto_command(player),
        Phase::AwaitExchange { actor, .. } if *actor == player => game.auto_command(player),
        _ => None,
    }
}

fn choose_action(game: &Game, player: PlayerId, rng: &mut impl Rng) -> Command {
    let coins = game.players[player.index()].coins;
    let targets: Vec<PlayerId> = game
        .living()
        .into_iter()
        .filter(|id| *id != player)
        .collect();
    if coins >= 10 || (coins >= 7 && rng.gen_bool(0.7)) {
        let target = targets[rng.gen_range(0..targets.len())];
        return Command::Act {
            action: Action::Coup { target },
        };
    }
    if coins >= 3 && holds(game, player, Role::Assassin) && rng.gen_bool(0.45) {
        let target = targets[rng.gen_range(0..targets.len())];
        return Command::Act {
            action: Action::Assassinate { target },
        };
    }
    if holds(game, player, Role::Duke) || rng.gen_bool(0.35) {
        return Command::Act {
            action: Action::Tax,
        };
    }
    if holds(game, player, Role::Captain) && rng.gen_bool(0.4) {
        let rich = targets
            .iter()
            .copied()
            .max_by_key(|id| game.players[id.index()].coins)
            .unwrap_or(targets[0]);
        return Command::Act {
            action: Action::Steal { target: rich },
        };
    }
    if holds(game, player, Role::Ambassador) && rng.gen_bool(0.25) {
        return Command::Act {
            action: Action::Exchange,
        };
    }
    if rng.gen_bool(0.3) {
        Command::Act {
            action: Action::ForeignAid,
        }
    } else {
        Command::Act {
            action: Action::Income,
        }
    }
}

fn holds(game: &Game, player: PlayerId, role: Role) -> bool {
    game.players[player.index()]
        .cards
        .iter()
        .any(|c| !c.revealed && c.role == role)
}
