use crate::rng::Rng;
use crate::types::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Game {
    pub seed: u64,
    rng: Rng,
    pub players: Vec<Player>,
    pub deck: Vec<Card>,
    pub treasury: u32,
    pub bank: u32,
    pub phase: Phase,
    pub actor: PlayerId,
    pub turn: u32,
}

impl Game {
    pub fn new(seed: u64, names: &[String]) -> Result<Self, Error> {
        if names.len() < MIN_PLAYERS || names.len() > MAX_PLAYERS {
            return Err(Error::InvalidSetup);
        }
        let mut seen = std::collections::BTreeSet::new();
        for name in names {
            if name.is_empty() || !seen.insert(name) {
                return Err(Error::InvalidSetup);
            }
        }

        let mut rng = Rng::new(seed);
        let mut deck = standard_deck();
        rng.shuffle(&mut deck);

        let start = PlayerId(0);
        let mut players = Vec::with_capacity(names.len());
        let mut paid = 0u32;
        for (i, name) in names.iter().enumerate() {
            let influences = vec![deck[i * 2], deck[i * 2 + 1]];
            let coins = starting_coins(names.len(), i, 0);
            paid += coins;
            players.push(Player {
                id: PlayerId(i as u8),
                name: name.clone(),
                coins,
                influences,
                revealed: Vec::new(),
            });
        }
        if paid > DEFAULT_BANK {
            return Err(Error::InvalidSetup);
        }
        let rest = deck.split_off(names.len() * 2);
        Ok(Self {
            seed,
            rng,
            players,
            deck: rest,
            treasury: DEFAULT_BANK - paid,
            bank: DEFAULT_BANK,
            phase: Phase::AwaitAction { actor: start },
            actor: start,
            turn: 1,
        })
    }

    pub fn player(&self, id: PlayerId) -> Result<&Player, Error> {
        self.players.get(id.idx()).ok_or(Error::UnknownPlayer)
    }

    pub fn player_mut(&mut self, id: PlayerId) -> Result<&mut Player, Error> {
        self.players.get_mut(id.idx()).ok_or(Error::UnknownPlayer)
    }

    pub fn living_ids(&self) -> Vec<PlayerId> {
        self.players
            .iter()
            .filter(|p| p.alive())
            .map(|p| p.id)
            .collect()
    }

    pub fn other_living(&self, id: PlayerId) -> Vec<PlayerId> {
        let n = self.players.len();
        let mut out = Vec::new();
        for step in 1..n {
            let idx = (id.idx() + step) % n;
            if self.players[idx].alive() {
                out.push(PlayerId(idx as u8));
            }
        }
        out
    }

    pub fn winner(&self) -> Option<PlayerId> {
        match self.phase {
            Phase::GameOver { winner } => Some(winner),
            _ => None,
        }
    }

    pub fn apply(&mut self, player: PlayerId, command: Command) -> Result<(), Error> {
        if matches!(self.phase, Phase::GameOver { .. }) {
            return Err(Error::GameOver);
        }
        let actor = self.player(player)?;
        if !actor.alive() {
            return Err(Error::Eliminated);
        }
        match command {
            Command::Income
            | Command::ForeignAid
            | Command::Tax
            | Command::Exchange
            | Command::Coup { .. }
            | Command::Assassinate { .. }
            | Command::Steal { .. } => self.apply_action(player, command.as_action().unwrap()),
            Command::Pass => self.apply_pass(player),
            Command::Challenge => self.apply_challenge(player),
            Command::Block { role } => self.apply_block(player, role),
            Command::Prove { influence_index } => self.apply_prove(player, influence_index),
            Command::Concede => self.apply_concede(player),
            Command::Reveal { influence_index } => self.apply_reveal(player, influence_index),
            Command::ReturnCards { i, j } => self.apply_return(player, i, j),
        }
    }

    fn apply_action(&mut self, player: PlayerId, action: Action) -> Result<(), Error> {
        match self.phase {
            Phase::AwaitAction { actor } if actor == player => {}
            Phase::AwaitAction { .. } => return Err(Error::NotActor),
            _ => return Err(Error::WrongPhase),
        }
        let coins = self.player(player)?.coins;
        if coins >= MUST_COUP_COINS && !matches!(action, Action::Coup { .. }) {
            return Err(Error::MustCoup);
        }
        if let Some(target) = action.target() {
            self.check_target(player, target)?;
        }
        if matches!(action, Action::Coup { .. }) && coins < COUP_COST {
            return Err(Error::InsufficientCoins);
        }
        if matches!(action, Action::Assassinate { .. }) && coins < ASSASSINATE_COST {
            return Err(Error::InsufficientCoins);
        }

        match action {
            Action::Coup { .. } => {
                self.pay(player, COUP_COST)?;
                self.resolve_action(player, action)
            }
            Action::Assassinate { .. } => {
                self.pay(player, ASSASSINATE_COST)?;
                self.open_challenge_or_continue(player, action)
            }
            Action::Income => self.resolve_action(player, action),
            Action::ForeignAid => self.open_block_or_resolve(player, action),
            Action::Tax | Action::Steal { .. } | Action::Exchange => {
                self.open_challenge_or_continue(player, action)
            }
        }
    }

    fn apply_pass(&mut self, player: PlayerId) -> Result<(), Error> {
        match self.phase.clone() {
            Phase::AwaitActionChallenge {
                actor,
                action,
                pending,
                ..
            } => {
                if actor == player {
                    return Err(Error::CannotChallengeSelf);
                }
                let pending = self.remove_pending(pending, player)?;
                if pending.is_empty() {
                    self.open_block_or_resolve(actor, action)
                } else {
                    if let Phase::AwaitActionChallenge { pending: slot, .. } = &mut self.phase {
                        *slot = pending;
                    }
                    Ok(())
                }
            }
            Phase::AwaitBlock {
                actor,
                action,
                pending,
            } => {
                let pending = self.remove_pending(pending, player)?;
                if pending.is_empty() {
                    self.resolve_action(actor, action)
                } else {
                    if let Phase::AwaitBlock { pending: slot, .. } = &mut self.phase {
                        *slot = pending;
                    }
                    Ok(())
                }
            }
            Phase::AwaitBlockChallenge {
                blocker, pending, ..
            } => {
                if blocker == player {
                    return Err(Error::CannotChallengeSelf);
                }
                let pending = self.remove_pending(pending, player)?;
                if pending.is_empty() {
                    self.end_turn()
                } else {
                    if let Phase::AwaitBlockChallenge { pending: slot, .. } = &mut self.phase {
                        *slot = pending;
                    }
                    Ok(())
                }
            }
            _ => Err(Error::WrongPhase),
        }
    }

    fn apply_challenge(&mut self, player: PlayerId) -> Result<(), Error> {
        match self.phase.clone() {
            Phase::AwaitActionChallenge {
                actor,
                action,
                claimed_role,
                pending,
            } => {
                if actor == player {
                    return Err(Error::CannotChallengeSelf);
                }
                if !pending.contains(&player) {
                    return Err(Error::AlreadyResponded);
                }
                self.phase = Phase::AwaitProve {
                    claimant: actor,
                    challenger: player,
                    claimed_role,
                    source: ChallengeSource::Action,
                    action,
                    actor,
                };
                Ok(())
            }
            Phase::AwaitBlockChallenge {
                actor,
                action,
                blocker,
                claimed_role,
                pending,
            } => {
                if blocker == player {
                    return Err(Error::CannotChallengeSelf);
                }
                if !pending.contains(&player) {
                    return Err(Error::AlreadyResponded);
                }
                self.phase = Phase::AwaitProve {
                    claimant: blocker,
                    challenger: player,
                    claimed_role,
                    source: ChallengeSource::Block,
                    action,
                    actor,
                };
                Ok(())
            }
            _ => Err(Error::WrongPhase),
        }
    }

    fn apply_block(&mut self, player: PlayerId, role: Role) -> Result<(), Error> {
        let Phase::AwaitBlock {
            actor,
            action,
            pending,
        } = self.phase.clone()
        else {
            return Err(Error::WrongPhase);
        };
        if !pending.contains(&player) {
            return Err(Error::NotEligibleToBlock);
        }
        if !legal_block_roles(&action).contains(&role) {
            return Err(Error::InvalidBlockRole);
        }
        let challenge_pending = self.other_living(player);
        if challenge_pending.is_empty() {
            return self.end_turn();
        }
        self.phase = Phase::AwaitBlockChallenge {
            actor,
            action,
            blocker: player,
            claimed_role: role,
            pending: challenge_pending,
        };
        Ok(())
    }

    fn apply_prove(&mut self, player: PlayerId, influence_index: u8) -> Result<(), Error> {
        let Phase::AwaitProve {
            claimant,
            challenger,
            claimed_role,
            source,
            action,
            actor,
        } = self.phase.clone()
        else {
            return Err(Error::WrongPhase);
        };
        if claimant != player {
            return Err(Error::NotActor);
        }
        let card = self
            .player(player)?
            .influences
            .get(influence_index as usize)
            .copied()
            .ok_or(Error::InvalidInfluenceIndex)?;
        if card.role != claimed_role {
            return Err(Error::CannotProve);
        }
        self.prove_claim(player, influence_index as usize)?;
        let then = match source {
            ChallengeSource::Action => Continuation::OpenBlockOrResolve { action, actor },
            ChallengeSource::Block => Continuation::BlockSucceeded,
        };
        self.lose_influence(challenger, then)
    }

    fn apply_concede(&mut self, player: PlayerId) -> Result<(), Error> {
        let Phase::AwaitProve {
            claimant,
            source,
            action,
            actor,
            ..
        } = self.phase.clone()
        else {
            return Err(Error::WrongPhase);
        };
        if claimant != player {
            return Err(Error::NotActor);
        }
        match source {
            ChallengeSource::Action => {
                self.refund_assassinate(actor, &action);
                self.lose_influence(claimant, Continuation::EndTurn)
            }
            ChallengeSource::Block => self.lose_influence(
                claimant,
                Continuation::AfterFailedBlockChallenge { action, actor },
            ),
        }
    }

    fn apply_reveal(&mut self, player: PlayerId, influence_index: u8) -> Result<(), Error> {
        let Phase::AwaitLoseInfluence {
            player: loser,
            then,
            ..
        } = self.phase.clone()
        else {
            return Err(Error::WrongPhase);
        };
        if loser != player {
            return Err(Error::NotActor);
        }
        if self
            .player(player)?
            .influences
            .get(influence_index as usize)
            .is_none()
        {
            return Err(Error::InvalidInfluenceIndex);
        }
        self.reveal_influence(player, influence_index as usize)?;
        self.run_continuation(then)
    }

    fn apply_return(&mut self, player: PlayerId, i: u8, j: u8) -> Result<(), Error> {
        let Phase::AwaitExchange { actor, drawn } = self.phase.clone() else {
            return Err(Error::WrongPhase);
        };
        if actor != player {
            return Err(Error::NotActor);
        }
        if i == j {
            return Err(Error::InvalidReturnCards);
        }
        let influences = self.player(player)?.influences.clone();
        let mut pool = influences.clone();
        pool.extend(drawn);
        let first = pool
            .get(i as usize)
            .copied()
            .ok_or(Error::InvalidReturnCards)?;
        let second = pool
            .get(j as usize)
            .copied()
            .ok_or(Error::InvalidReturnCards)?;
        let keep: Vec<Card> = pool
            .iter()
            .enumerate()
            .filter(|(idx, _)| *idx != i as usize && *idx != j as usize)
            .map(|(_, c)| *c)
            .collect();
        if keep.len() != influences.len() {
            return Err(Error::InvalidReturnCards);
        }
        let mut deck = self.deck.clone();
        deck.push(first);
        deck.push(second);
        self.rng.shuffle(&mut deck);
        self.deck = deck;
        self.player_mut(player)?.influences = keep;
        self.end_turn()
    }

    fn open_challenge_or_continue(&mut self, actor: PlayerId, action: Action) -> Result<(), Error> {
        if let Some(claimed_role) = action.claimed_role() {
            let pending = self.other_living(actor);
            if pending.is_empty() {
                return self.open_block_or_resolve(actor, action);
            }
            self.phase = Phase::AwaitActionChallenge {
                actor,
                action,
                claimed_role,
                pending,
            };
            Ok(())
        } else {
            self.open_block_or_resolve(actor, action)
        }
    }

    fn open_block_or_resolve(&mut self, actor: PlayerId, action: Action) -> Result<(), Error> {
        if let Some(winner) = self.living_winner() {
            self.phase = Phase::GameOver { winner };
            return Ok(());
        }
        if !is_blockable(&action) {
            return self.resolve_action(actor, action);
        }
        let pending = self.eligible_blockers(actor, &action);
        if pending.is_empty() {
            return self.resolve_action(actor, action);
        }
        self.phase = Phase::AwaitBlock {
            actor,
            action,
            pending,
        };
        Ok(())
    }

    fn eligible_blockers(&self, actor: PlayerId, action: &Action) -> Vec<PlayerId> {
        match action {
            Action::ForeignAid => self.other_living(actor),
            Action::Steal { target } | Action::Assassinate { target } => {
                if self.player(*target).map(|p| p.alive()).unwrap_or(false) {
                    vec![*target]
                } else {
                    Vec::new()
                }
            }
            _ => Vec::new(),
        }
    }

    fn resolve_action(&mut self, actor: PlayerId, action: Action) -> Result<(), Error> {
        if let Some(winner) = self.living_winner() {
            self.phase = Phase::GameOver { winner };
            return Ok(());
        }
        match action {
            Action::Income => {
                let taken = self.take_treasury(1);
                self.player_mut(actor)?.coins += taken;
                self.end_turn()
            }
            Action::ForeignAid => {
                let taken = self.take_treasury(2);
                self.player_mut(actor)?.coins += taken;
                self.end_turn()
            }
            Action::Tax => {
                let taken = self.take_treasury(3);
                self.player_mut(actor)?.coins += taken;
                self.end_turn()
            }
            Action::Coup { target } | Action::Assassinate { target } => {
                if !self.player(target)?.alive() {
                    return self.end_turn();
                }
                self.lose_influence(target, Continuation::EndTurn)
            }
            Action::Steal { target } => {
                if !self.player(target)?.alive() {
                    return self.end_turn();
                }
                let amount = self.player(target)?.coins.min(2);
                self.player_mut(target)?.coins -= amount;
                self.player_mut(actor)?.coins += amount;
                self.end_turn()
            }
            Action::Exchange => {
                if self.deck.len() < 2 {
                    return self.end_turn();
                }
                let drawn = vec![self.deck.remove(0), self.deck.remove(0)];
                self.phase = Phase::AwaitExchange { actor, drawn };
                Ok(())
            }
        }
    }

    fn lose_influence(&mut self, player: PlayerId, then: Continuation) -> Result<(), Error> {
        if let Some(winner) = self.living_winner() {
            self.phase = Phase::GameOver { winner };
            return Ok(());
        }
        let count = self.player(player)?.influences.len();
        if count == 0 {
            return self.run_continuation(then);
        }
        if count == 1 {
            self.reveal_influence(player, 0)?;
            if let Some(winner) = self.living_winner() {
                self.phase = Phase::GameOver { winner };
                return Ok(());
            }
            return self.run_continuation(then);
        }
        self.phase = Phase::AwaitLoseInfluence {
            actor: self.actor,
            player,
            then,
        };
        Ok(())
    }

    fn run_continuation(&mut self, then: Continuation) -> Result<(), Error> {
        if let Some(winner) = self.living_winner() {
            self.phase = Phase::GameOver { winner };
            return Ok(());
        }
        match then {
            Continuation::EndTurn => self.end_turn(),
            Continuation::OpenBlockOrResolve { action, actor } => {
                self.open_block_or_resolve(actor, action)
            }
            Continuation::ResolveAction { action, actor } => self.resolve_action(actor, action),
            Continuation::CancelAction { action, actor } => self.cancel_action(actor, action),
            Continuation::BlockSucceeded => self.end_turn(),
            Continuation::AfterFailedBlockChallenge { action, actor } => {
                self.resolve_action(actor, action)
            }
        }
    }

    fn cancel_action(&mut self, actor: PlayerId, action: Action) -> Result<(), Error> {
        self.refund_assassinate(actor, &action);
        self.end_turn()
    }

    fn end_turn(&mut self) -> Result<(), Error> {
        if let Some(winner) = self.living_winner() {
            self.phase = Phase::GameOver { winner };
            return Ok(());
        }
        let next = self.next_living(self.actor);
        self.actor = next;
        self.turn += 1;
        self.phase = Phase::AwaitAction { actor: next };
        Ok(())
    }

    fn next_living(&self, from: PlayerId) -> PlayerId {
        let n = self.players.len();
        for step in 1..=n {
            let idx = (from.idx() + step) % n;
            if self.players[idx].alive() {
                return PlayerId(idx as u8);
            }
        }
        from
    }

    fn living_winner(&self) -> Option<PlayerId> {
        let living = self.living_ids();
        if living.len() == 1 {
            Some(living[0])
        } else {
            None
        }
    }

    fn reveal_influence(&mut self, player: PlayerId, index: usize) -> Result<(), Error> {
        let card = {
            let p = self.player_mut(player)?;
            if index >= p.influences.len() {
                return Err(Error::InvalidInfluenceIndex);
            }
            p.influences.remove(index)
        };
        self.player_mut(player)?.revealed.push(card);
        if !self.player(player)?.alive() {
            let coins = self.player(player)?.coins;
            if coins > 0 {
                self.player_mut(player)?.coins = 0;
                self.treasury += coins;
            }
        }
        Ok(())
    }

    fn prove_claim(&mut self, claimant: PlayerId, index: usize) -> Result<(), Error> {
        let card = {
            let p = self.player_mut(claimant)?;
            p.influences.remove(index)
        };
        let mut deck = self.deck.clone();
        deck.push(card);
        self.rng.shuffle(&mut deck);
        let drawn = deck.remove(0);
        self.deck = deck;
        self.player_mut(claimant)?.influences.push(drawn);
        Ok(())
    }

    fn pay(&mut self, player: PlayerId, amount: u32) -> Result<(), Error> {
        let coins = self.player(player)?.coins;
        if coins < amount {
            return Err(Error::InsufficientCoins);
        }
        self.player_mut(player)?.coins -= amount;
        self.treasury += amount;
        Ok(())
    }

    fn take_treasury(&mut self, amount: u32) -> u32 {
        let taken = amount.min(self.treasury);
        self.treasury -= taken;
        taken
    }

    fn refund_assassinate(&mut self, actor: PlayerId, action: &Action) {
        if matches!(action, Action::Assassinate { .. }) {
            if let Ok(p) = self.player_mut(actor) {
                p.coins += ASSASSINATE_COST;
            }
            self.treasury = self.treasury.saturating_sub(ASSASSINATE_COST);
        }
    }

    fn check_target(&self, actor: PlayerId, target: PlayerId) -> Result<(), Error> {
        if target == actor {
            return Err(Error::CannotTargetSelf);
        }
        let p = self.player(target)?;
        if !p.alive() {
            return Err(Error::InvalidTarget);
        }
        Ok(())
    }

    fn remove_pending(
        &self,
        pending: Vec<PlayerId>,
        player: PlayerId,
    ) -> Result<Vec<PlayerId>, Error> {
        if !pending.contains(&player) {
            return Err(Error::AlreadyResponded);
        }
        Ok(pending.into_iter().filter(|id| *id != player).collect())
    }
}

pub fn legal_moves(game: &Game) -> Vec<RecordedMove> {
    match &game.phase {
        Phase::GameOver { .. } => Vec::new(),
        Phase::AwaitAction { actor } => action_commands(game, *actor)
            .into_iter()
            .map(|command| RecordedMove {
                player: *actor,
                command,
            })
            .collect(),
        Phase::AwaitActionChallenge { pending, .. }
        | Phase::AwaitBlockChallenge { pending, .. } => pending
            .iter()
            .flat_map(|player| {
                [
                    RecordedMove {
                        player: *player,
                        command: Command::Challenge,
                    },
                    RecordedMove {
                        player: *player,
                        command: Command::Pass,
                    },
                ]
            })
            .collect(),
        Phase::AwaitBlock {
            action, pending, ..
        } => pending
            .iter()
            .flat_map(|player| {
                let mut moves = vec![RecordedMove {
                    player: *player,
                    command: Command::Pass,
                }];
                for role in legal_block_roles(action) {
                    moves.push(RecordedMove {
                        player: *player,
                        command: Command::Block { role: *role },
                    });
                }
                moves
            })
            .collect(),
        Phase::AwaitProve {
            claimant,
            claimed_role,
            ..
        } => {
            let mut moves = vec![RecordedMove {
                player: *claimant,
                command: Command::Concede,
            }];
            if let Ok(player) = game.player(*claimant) {
                for (i, card) in player.influences.iter().enumerate() {
                    if card.role == *claimed_role {
                        moves.push(RecordedMove {
                            player: *claimant,
                            command: Command::Prove {
                                influence_index: i as u8,
                            },
                        });
                    }
                }
            }
            moves
        }
        Phase::AwaitLoseInfluence { player, .. } => {
            let count = game
                .player(*player)
                .map(|p| p.influences.len())
                .unwrap_or(0);
            (0..count)
                .map(|i| RecordedMove {
                    player: *player,
                    command: Command::Reveal {
                        influence_index: i as u8,
                    },
                })
                .collect()
        }
        Phase::AwaitExchange { actor, drawn } => {
            let influences = game.player(*actor).map(|p| p.influences.len()).unwrap_or(0);
            let pool = influences + drawn.len();
            let mut moves = Vec::new();
            for i in 0..pool {
                for j in (i + 1)..pool {
                    moves.push(RecordedMove {
                        player: *actor,
                        command: Command::ReturnCards {
                            i: i as u8,
                            j: j as u8,
                        },
                    });
                }
            }
            moves
        }
    }
}

pub fn legal_moves_for(game: &Game, player: PlayerId) -> Vec<Command> {
    legal_moves(game)
        .into_iter()
        .filter(|m| m.player == player)
        .map(|m| m.command)
        .collect()
}

pub fn acting_players(game: &Game) -> Vec<PlayerId> {
    let mut ids = Vec::new();
    for mv in legal_moves(game) {
        if !ids.contains(&mv.player) {
            ids.push(mv.player);
        }
    }
    ids
}

fn action_commands(game: &Game, actor: PlayerId) -> Vec<Command> {
    let Ok(player) = game.player(actor) else {
        return Vec::new();
    };
    if !player.alive() {
        return Vec::new();
    }
    let opponents = game.other_living(actor);
    let mut coups = Vec::new();
    if player.coins >= COUP_COST {
        for target in &opponents {
            coups.push(Command::Coup { target: *target });
        }
    }
    if player.coins >= MUST_COUP_COINS {
        return coups;
    }
    let mut commands = vec![
        Command::Income,
        Command::ForeignAid,
        Command::Tax,
        Command::Exchange,
    ];
    commands.extend(coups);
    if player.coins >= ASSASSINATE_COST {
        for target in &opponents {
            commands.push(Command::Assassinate { target: *target });
        }
    }
    for target in &opponents {
        commands.push(Command::Steal { target: *target });
    }
    commands
}

fn starting_coins(player_count: usize, index: usize, start: usize) -> u32 {
    if player_count == 2 && index == start {
        1
    } else {
        2
    }
}

fn standard_deck() -> Vec<Card> {
    let mut cards = Vec::with_capacity(CARD_COUNT);
    let mut id = 0u8;
    for role in Role::ALL {
        for _ in 0..COPIES_PER_ROLE {
            cards.push(Card { id, role });
            id += 1;
        }
    }
    cards
}

pub fn check_invariants(game: &Game) -> Result<(), Error> {
    let mut ids = [false; CARD_COUNT];
    let mut counts = [0u8; 5];
    let mut mark = |card: Card| -> Result<(), Error> {
        if card.id as usize >= CARD_COUNT || ids[card.id as usize] {
            return Err(Error::InvalidSetup);
        }
        ids[card.id as usize] = true;
        counts[card.role.index()] += 1;
        Ok(())
    };
    for player in &game.players {
        if player.coins > game.bank {
            return Err(Error::InvalidSetup);
        }
        for card in player.influences.iter().chain(player.revealed.iter()) {
            mark(*card)?;
        }
    }
    for card in &game.deck {
        mark(*card)?;
    }
    if let Phase::AwaitExchange { drawn, .. } = &game.phase {
        for card in drawn {
            mark(*card)?;
        }
    }
    if ids.iter().any(|seen| !seen) {
        return Err(Error::InvalidSetup);
    }
    if counts.iter().any(|c| *c != COPIES_PER_ROLE) {
        return Err(Error::InvalidSetup);
    }
    let coins: u32 = game.players.iter().map(|p| p.coins).sum::<u32>() + game.treasury;
    if coins != game.bank {
        return Err(Error::InvalidSetup);
    }
    match game.phase {
        Phase::GameOver { winner } => {
            if game.living_ids() != vec![winner] {
                return Err(Error::InvalidSetup);
            }
        }
        _ => {
            if legal_moves(game).is_empty() {
                return Err(Error::InvalidSetup);
            }
        }
    }
    Ok(())
}
