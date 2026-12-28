use crate::engine::{legal_commands, Command, Game, Phase, Role};

fn holds(game: &Game, player_id: &str, role: Role) -> bool {
    game.players
        .iter()
        .find(|player| player.id == player_id)
        .map(|player| player.influences.iter().any(|card| card.role == role))
        .unwrap_or(false)
}

fn role_value(role: Role) -> u32 {
    match role {
        Role::Duke => 5,
        Role::Contessa => 4,
        Role::Captain => 3,
        Role::Assassin => 3,
        Role::Ambassador => 2,
    }
}

fn score_action(game: &Game, bot_id: &str, command: &Command) -> i32 {
    let bot = game.players.iter().find(|player| player.id == bot_id);
    match command {
        Command::Coup { target } => {
            let target = game.players.iter().find(|player| player.id == *target);
            50 + (2 - target
                .map(|player| player.influences.len() as i32)
                .unwrap_or(0))
                * 20
                + target.map(|player| player.coins as i32).unwrap_or(0)
        }
        Command::Assassinate { target } => {
            let target = game.players.iter().find(|player| player.id == *target);
            let honest = if holds(game, bot_id, Role::Assassin) {
                18
            } else {
                4
            };
            honest
                + (2 - target
                    .map(|player| player.influences.len() as i32)
                    .unwrap_or(0))
                    * 12
        }
        Command::Tax => {
            if holds(game, bot_id, Role::Duke) {
                28
            } else {
                12
            }
        }
        Command::Steal { target } => {
            let target = game.players.iter().find(|player| player.id == *target);
            let honest = if holds(game, bot_id, Role::Captain) {
                16
            } else {
                6
            };
            honest + target.map(|player| player.coins.min(2) as i32).unwrap_or(0) * 4
        }
        Command::Exchange => {
            if holds(game, bot_id, Role::Ambassador) {
                14
            } else {
                5
            }
        }
        Command::ForeignAid => 11,
        Command::Income => {
            if bot.map(|player| player.coins).unwrap_or(0) < 3 {
                10
            } else {
                7
            }
        }
        _ => 0,
    }
}

pub fn choose_bot_command(game: &Game, bot_id: &str, seed: u64) -> Option<Command> {
    let legal = legal_commands(game, bot_id);
    if legal.is_empty() {
        return None;
    }
    let mut rng = crate::engine::SeedRng::new(seed);
    let next = |rng: &mut crate::engine::SeedRng| {
        (crate::engine::GameRng::next_u32(rng) as f32) / (u32::MAX as f32)
    };
    match &game.phase {
        Phase::AwaitAction { .. } => {
            let mut ranked = legal.clone();
            ranked.sort_by(|left, right| {
                score_action(game, bot_id, right).cmp(&score_action(game, bot_id, left))
            });
            if ranked.len() > 1 && next(&mut rng) < 0.15 {
                ranked.get(1).cloned()
            } else {
                ranked.first().cloned()
            }
        }
        Phase::AwaitActionChallenge { .. } | Phase::AwaitBlockChallenge { .. } => {
            let challenge = legal
                .iter()
                .find(|command| matches!(command, Command::Challenge));
            let pass = legal
                .iter()
                .find(|command| matches!(command, Command::Pass))
                .cloned()
                .or_else(|| legal.first().cloned());
            if challenge.is_some() && next(&mut rng) < 0.18 {
                Some(Command::Challenge)
            } else {
                pass
            }
        }
        Phase::AwaitBlock { .. } => {
            let honest = legal.iter().find(|command| match command {
                Command::Block { role } => holds(game, bot_id, *role),
                _ => false,
            });
            if let Some(command) = honest {
                return Some(command.clone());
            }
            if next(&mut rng) < 0.2 {
                legal
                    .iter()
                    .find(|command| matches!(command, Command::Block { .. }))
                    .cloned()
                    .or_else(|| {
                        legal
                            .iter()
                            .find(|command| matches!(command, Command::Pass))
                            .cloned()
                    })
            } else {
                legal
                    .iter()
                    .find(|command| matches!(command, Command::Pass))
                    .cloned()
            }
        }
        Phase::AwaitProve { .. } => legal
            .iter()
            .find(|command| matches!(command, Command::Prove { .. }))
            .cloned()
            .or_else(|| {
                legal
                    .iter()
                    .find(|command| matches!(command, Command::Concede))
                    .cloned()
            }),
        Phase::AwaitLoseInfluence { .. } => {
            let bot = game.players.iter().find(|player| player.id == bot_id);
            let mut reveals: Vec<Command> = legal
                .iter()
                .filter(|command| matches!(command, Command::Reveal { .. }))
                .cloned()
                .collect();
            reveals.sort_by_key(|command| match command {
                Command::Reveal { influence_index } => bot
                    .and_then(|player| player.influences.get(*influence_index))
                    .map(|card| role_value(card.role))
                    .unwrap_or(0),
                _ => 0,
            });
            reveals.first().cloned().or_else(|| legal.first().cloned())
        }
        Phase::AwaitExchange { drawn, .. } => {
            let bot = game.players.iter().find(|player| player.id == bot_id);
            let mut pool = bot
                .map(|player| player.influences.clone())
                .unwrap_or_default();
            pool.extend(drawn.clone());
            let mut best = legal.first().cloned();
            let mut best_score = -1i32;
            for command in &legal {
                if let Command::ReturnCards { card_ids } = command {
                    let kept: i32 = pool
                        .iter()
                        .filter(|card| card.id != card_ids[0] && card.id != card_ids[1])
                        .map(|card| role_value(card.role) as i32)
                        .sum();
                    if kept > best_score {
                        best_score = kept;
                        best = Some(command.clone());
                    }
                }
            }
            best
        }
        Phase::GameOver { .. } => None,
    }
}
