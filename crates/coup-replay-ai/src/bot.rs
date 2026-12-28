use crate::engine::{acting_players, legal_moves_for, Game};
use crate::rng::Rng;
use crate::types::*;

#[derive(Clone, Debug)]
pub struct CardCount {
    pub face_up: [u8; 5],
    pub mine: [u8; 5],
    pub unknown: [u8; 5],
}

impl CardCount {
    pub fn from_game(game: &Game, me: PlayerId) -> Self {
        let mut face_up = [0u8; 5];
        let mut mine = [0u8; 5];
        for player in &game.players {
            for card in &player.revealed {
                face_up[card.role.index()] += 1;
            }
            if player.id == me {
                for card in &player.influences {
                    mine[card.role.index()] += 1;
                }
            }
        }
        if let Phase::AwaitExchange { actor, drawn } = &game.phase {
            if *actor == me {
                for card in drawn {
                    mine[card.role.index()] += 1;
                }
            }
        }
        let mut unknown = [0u8; 5];
        for role in Role::ALL {
            let i = role.index();
            unknown[i] = COPIES_PER_ROLE
                .saturating_sub(face_up[i])
                .saturating_sub(mine[i]);
        }
        Self {
            face_up,
            mine,
            unknown,
        }
    }

    pub fn holds(&self, role: Role) -> bool {
        self.mine[role.index()] > 0
    }

    pub fn impossible(&self, role: Role) -> bool {
        !self.holds(role) && self.unknown[role.index()] == 0
    }

    pub fn remaining_world(&self, role: Role) -> u8 {
        COPIES_PER_ROLE.saturating_sub(self.face_up[role.index()])
    }
}

#[derive(Clone, Debug)]
pub struct SmartBot {
    pub seed: u64,
    rng: Rng,
}

impl SmartBot {
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            rng: Rng::new(seed),
        }
    }

    pub fn choose(&mut self, game: &Game, me: PlayerId) -> Result<Command, Error> {
        let legal = legal_moves_for(game, me);
        if legal.is_empty() {
            return Err(Error::IllegalMove);
        }
        let count = CardCount::from_game(game, me);
        let choice = match &game.phase {
            Phase::AwaitAction { .. } => self.choose_action(game, me, &legal, &count),
            Phase::AwaitActionChallenge {
                claimed_role,
                actor,
                ..
            } => self.choose_challenge(
                game,
                me,
                Claim {
                    claimant: *actor,
                    role: *claimed_role,
                    blocking: false,
                },
                &legal,
                &count,
            ),
            Phase::AwaitBlockChallenge {
                claimed_role,
                blocker,
                ..
            } => self.choose_challenge(
                game,
                me,
                Claim {
                    claimant: *blocker,
                    role: *claimed_role,
                    blocking: true,
                },
                &legal,
                &count,
            ),
            Phase::AwaitBlock { action, .. } => self.choose_block(game, me, action, &legal, &count),
            Phase::AwaitProve { .. } => self.choose_prove(&legal),
            Phase::AwaitLoseInfluence { .. } => self.choose_reveal(game, me, &legal, &count),
            Phase::AwaitExchange { drawn, .. } => self.choose_exchange(game, me, drawn, &legal),
            Phase::GameOver { .. } => return Err(Error::GameOver),
        };
        if legal.contains(&choice) {
            Ok(choice)
        } else {
            Ok(legal[self.rng.usize(legal.len())])
        }
    }

    fn choose_action(
        &mut self,
        game: &Game,
        me: PlayerId,
        legal: &[Command],
        count: &CardCount,
    ) -> Command {
        let player = game.player(me).expect("bot player");
        if player.coins >= MUST_COUP_COINS {
            return self.best_coup(game, me, legal);
        }

        let mut scored: Vec<(i32, Command)> = Vec::new();
        for command in legal {
            if let Some(role) = claimed_role_of(command) {
                if count.impossible(role) {
                    continue;
                }
            }
            scored.push((self.score_action(game, me, command, count), *command));
        }
        if scored.is_empty() {
            return legal
                .iter()
                .find(|c| {
                    claimed_role_of(c)
                        .map(|r| !count.impossible(r))
                        .unwrap_or(true)
                })
                .copied()
                .unwrap_or(legal[0]);
        }
        scored.sort_by(|a, b| b.0.cmp(&a.0));
        let top = scored[0].0;
        let pool: Vec<Command> = scored
            .into_iter()
            .filter(|(score, _)| *score >= top - 8)
            .map(|(_, command)| command)
            .collect();
        pool[self.rng.usize(pool.len())]
    }

    fn score_action(
        &mut self,
        game: &Game,
        me: PlayerId,
        command: &Command,
        count: &CardCount,
    ) -> i32 {
        let player = game.player(me).expect("bot player");
        match command {
            Command::Income => 12,
            Command::ForeignAid => {
                let dukes_up = count.face_up[Role::Duke.index()];
                if dukes_up >= 2 {
                    28
                } else {
                    18
                }
            }
            Command::Tax => {
                if count.holds(Role::Duke) {
                    40
                } else if count.impossible(Role::Duke) {
                    -100
                } else {
                    let risk = 18 - (count.unknown[Role::Duke.index()] as i32) * 3;
                    26 - risk + self.rng.usize(7) as i32
                }
            }
            Command::Exchange => {
                if count.holds(Role::Ambassador) {
                    30
                } else if count.impossible(Role::Ambassador) {
                    -100
                } else if self.hand_is_weak(count) {
                    22
                } else {
                    10
                }
            }
            Command::Steal { target } => {
                let loot = game.player(*target).map(|p| p.coins.min(2)).unwrap_or(0) as i32;
                if count.holds(Role::Captain) {
                    24 + loot * 4
                } else if count.impossible(Role::Captain) {
                    -100
                } else {
                    8 + loot * 3
                }
            }
            Command::Assassinate { target } => {
                let threat = threat_score(game, *target);
                if count.holds(Role::Assassin) {
                    26 + threat
                } else if count.impossible(Role::Assassin) {
                    -100
                } else if player.coins >= 6 {
                    14 + threat / 2
                } else {
                    6
                }
            }
            Command::Coup { target } => {
                let threat = threat_score(game, *target);
                if player.coins >= 7 {
                    20 + threat + (player.coins as i32)
                } else {
                    -50
                }
            }
            _ => 0,
        }
    }

    fn best_coup(&mut self, game: &Game, me: PlayerId, legal: &[Command]) -> Command {
        let mut best = legal[0];
        let mut best_score = i32::MIN;
        for command in legal {
            if let Command::Coup { target } = command {
                let score = threat_score(game, *target);
                if score > best_score {
                    best_score = score;
                    best = *command;
                }
            }
        }
        let _ = me;
        best
    }

    fn choose_challenge(
        &mut self,
        game: &Game,
        me: PlayerId,
        claim: Claim,
        legal: &[Command],
        count: &CardCount,
    ) -> Command {
        let claimant = claim.claimant;
        let role = claim.role;
        if count.impossible(role) {
            return Command::Challenge;
        }
        let claimant_cards = game
            .player(claimant)
            .map(|p| p.influences.len())
            .unwrap_or(1) as f64;
        let unknown_cards = unknown_card_count(game, me).max(1) as f64;
        let copies = count.unknown[role.index()] as f64;
        let p_has = 1.0 - ((unknown_cards - copies).max(0.0) / unknown_cards).powf(claimant_cards);
        let mut p_challenge =
            if count.holds(role) && count.mine[role.index()] + count.face_up[role.index()] >= 2 {
                0.55
            } else {
                (1.0 - p_has) * 0.45
            };
        if claim.blocking {
            p_challenge += 0.1;
        }
        if self.rng.chance(p_challenge.clamp(0.05, 0.85)) && legal.contains(&Command::Challenge) {
            Command::Challenge
        } else {
            Command::Pass
        }
    }

    fn choose_block(
        &mut self,
        game: &Game,
        me: PlayerId,
        action: &Action,
        legal: &[Command],
        count: &CardCount,
    ) -> Command {
        let roles = legal_block_roles(action);
        let mut truthful = Vec::new();
        let mut bluffs = Vec::new();
        for role in roles {
            if count.holds(*role) {
                truthful.push(*role);
            } else if !count.impossible(*role) {
                bluffs.push(*role);
            }
        }
        if !truthful.is_empty() {
            let p = match action {
                Action::Assassinate { .. } => 0.92,
                Action::Steal { .. } => 0.8,
                Action::ForeignAid => 0.7,
                _ => 0.6,
            };
            if self.rng.chance(p) {
                return Command::Block {
                    role: truthful[self.rng.usize(truthful.len())],
                };
            }
        }
        let lives = game.player(me).map(|p| p.influences.len()).unwrap_or(1);
        let bluff_p = match action {
            Action::Assassinate { .. } if lives == 1 => 0.55,
            Action::Assassinate { .. } => 0.22,
            Action::Steal { .. } => 0.18,
            Action::ForeignAid => 0.12,
            _ => 0.0,
        };
        if !bluffs.is_empty() && self.rng.chance(bluff_p) {
            return Command::Block {
                role: bluffs[self.rng.usize(bluffs.len())],
            };
        }
        if legal.contains(&Command::Pass) {
            Command::Pass
        } else {
            legal[0]
        }
    }

    fn choose_prove(&self, legal: &[Command]) -> Command {
        legal
            .iter()
            .find(|c| matches!(c, Command::Prove { .. }))
            .copied()
            .unwrap_or(Command::Concede)
    }

    fn choose_reveal(
        &self,
        game: &Game,
        me: PlayerId,
        legal: &[Command],
        count: &CardCount,
    ) -> Command {
        let player = match game.player(me) {
            Ok(p) => p,
            Err(_) => return legal[0],
        };
        let mut worst = 0usize;
        let mut worst_value = i32::MAX;
        for (i, card) in player.influences.iter().enumerate() {
            let value = card_keep_value(card.role, count, player.coins);
            if value < worst_value {
                worst_value = value;
                worst = i;
            }
        }
        let choice = Command::Reveal {
            influence_index: worst as u8,
        };
        if legal.contains(&choice) {
            choice
        } else {
            legal[0]
        }
    }

    fn choose_exchange(
        &self,
        game: &Game,
        me: PlayerId,
        drawn: &[Card],
        legal: &[Command],
    ) -> Command {
        let player = match game.player(me) {
            Ok(p) => p,
            Err(_) => return legal[0],
        };
        let mut pool = player.influences.clone();
        pool.extend_from_slice(drawn);
        let keep_n = player.influences.len();
        let count = CardCount::from_game(game, me);
        let mut best = legal[0];
        let mut best_score = i32::MIN;
        for command in legal {
            if let Command::ReturnCards { i, j } = command {
                let kept: Vec<Role> = pool
                    .iter()
                    .enumerate()
                    .filter(|(idx, _)| *idx != *i as usize && *idx != *j as usize)
                    .map(|(_, c)| c.role)
                    .collect();
                if kept.len() != keep_n {
                    continue;
                }
                let score: i32 = kept
                    .iter()
                    .map(|role| card_keep_value(*role, &count, player.coins))
                    .sum();
                if score > best_score {
                    best_score = score;
                    best = *command;
                }
            }
        }
        best
    }

    fn hand_is_weak(&self, count: &CardCount) -> bool {
        !count.holds(Role::Duke)
            && !count.holds(Role::Captain)
            && !count.holds(Role::Assassin)
            && !count.holds(Role::Contessa)
    }
}

struct Claim {
    claimant: PlayerId,
    role: Role,
    blocking: bool,
}

pub fn play_bot_game(seed: u64, names: &[String]) -> Result<(crate::replay::Replay, Game), Error> {
    let mut game = Game::new(seed, names)?;
    let mut replay = crate::replay::Replay::new(seed, names.to_vec());
    let mut bots: Vec<SmartBot> = names
        .iter()
        .enumerate()
        .map(|(i, _)| SmartBot::new(seed ^ ((i as u64 + 1) * 0x9E37_79B9)))
        .collect();
    let mut steps = 0usize;
    while game.winner().is_none() {
        steps += 1;
        if steps > 8_000 {
            return Err(Error::IllegalMove);
        }
        let actors = acting_players(&game);
        let actor = *actors.first().ok_or(Error::IllegalMove)?;
        let command = bots[actor.idx()].choose(&game, actor)?;
        let legal = legal_moves_for(&game, actor);
        if !legal.contains(&command) {
            return Err(Error::IllegalMove);
        }
        game.apply(actor, command)?;
        replay.record(RecordedMove {
            player: actor,
            command,
        });
        crate::engine::check_invariants(&game)?;
    }
    Ok((replay, game))
}

fn claimed_role_of(command: &Command) -> Option<Role> {
    command.as_action().and_then(|a| a.claimed_role())
}

fn threat_score(game: &Game, target: PlayerId) -> i32 {
    match game.player(target) {
        Ok(p) => p.coins as i32 + (p.influences.len() as i32) * 6,
        Err(_) => 0,
    }
}

fn unknown_card_count(game: &Game, me: PlayerId) -> usize {
    let mut n = game.deck.len();
    for player in &game.players {
        if player.id != me {
            n += player.influences.len();
        }
    }
    n
}

fn card_keep_value(role: Role, count: &CardCount, coins: u32) -> i32 {
    let mut value = match role {
        Role::Duke => 8,
        Role::Captain => 7,
        Role::Assassin => {
            if coins >= 3 {
                7
            } else {
                5
            }
        }
        Role::Ambassador => 5,
        Role::Contessa => 6,
    };
    if count.face_up[role.index()] >= 2 {
        value += 2;
    }
    value
}
