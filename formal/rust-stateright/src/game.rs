//! Reduced Coup engine that preserves the multiplayer room's turn, challenge,
//! block, prove/concede, and single-resolution rules from `packages/coup-engine`.
//!
//! Cards and hidden information are abstracted to influence counts. The room
//! protocol only needs phase windows, first-response-wins, and a reachable
//! winner. Starting influence is 1 so a bounded command budget can finish a
//! game; elimination, coin accounting, and winner detection follow the same
//! rules as the TypeScript engine.

use std::fmt;

pub const MAX_SEATS: usize = 3;

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct SeatId(pub u8);

impl SeatId {
    pub fn idx(self) -> usize {
        self.0 as usize
    }
}

impl fmt::Display for SeatId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "s{}", self.0)
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum GameCmd {
    Income,
    Tax,
    ForeignAid,
    Challenge,
    Pass,
    Block,
    Prove,
    Concede,
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum ActionKind {
    Income,
    Tax,
    ForeignAid,
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Phase {
    Lobby,
    AwaitAction {
        actor: SeatId,
    },
    AwaitActionChallenge {
        actor: SeatId,
        pending: u8,
        action: ActionKind,
    },
    AwaitProve {
        claimant: SeatId,
        challenger: SeatId,
        source_block: bool,
        action: ActionKind,
        actor: SeatId,
    },
    AwaitBlock {
        actor: SeatId,
        pending: u8,
        action: ActionKind,
    },
    AwaitBlockChallenge {
        actor: SeatId,
        blocker: SeatId,
        pending: u8,
        action: ActionKind,
    },
    GameOver {
        winner: SeatId,
    },
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Player {
    pub coins: u8,
    pub influence: u8,
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct Game {
    pub players: [Player; MAX_SEATS],
    pub seat_count: u8,
    pub treasury: u8,
    pub phase: Phase,
    pub actor: SeatId,
    pub turn: u8,
    pub window_id: u8,
    /// Successful challenge resolutions observed in the current window.
    pub challenge_resolutions: u8,
    /// Successful block resolutions observed in the current window.
    pub block_resolutions: u8,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ApplyErr {
    GameOver,
    WrongPhase,
    NotActor,
    AlreadyResponded,
    CannotChallengeSelf,
    Eliminated,
    NotEligibleToBlock,
}

impl Game {
    pub fn new(seat_count: u8) -> Self {
        let mut players = [Player {
            coins: 0,
            influence: 0,
        }; MAX_SEATS];
        for i in 0..seat_count as usize {
            players[i] = Player {
                coins: 2,
                influence: 1,
            };
        }
        Self {
            players,
            seat_count,
            treasury: 20,
            phase: Phase::AwaitAction { actor: SeatId(0) },
            actor: SeatId(0),
            turn: 1,
            window_id: 0,
            challenge_resolutions: 0,
            block_resolutions: 0,
        }
    }

    pub fn fingerprint(&self) -> u64 {
        // Compact digest used by the room to detect duplicate-command mutation.
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        let mix = |h: &mut u64, v: u64| {
            *h ^= v;
            *h = h.wrapping_mul(0x100_0000_01b3);
        };
        mix(&mut h, self.seat_count as u64);
        mix(&mut h, self.treasury as u64);
        mix(&mut h, self.actor.0 as u64);
        mix(&mut h, self.turn as u64);
        mix(&mut h, self.window_id as u64);
        mix(&mut h, phase_tag(self.phase) as u64);
        for p in self.players.iter().take(self.seat_count as usize) {
            mix(&mut h, p.coins as u64);
            mix(&mut h, p.influence as u64);
        }
        h
    }

    pub fn living_winner(&self) -> Option<SeatId> {
        let mut winner = None;
        let mut count = 0u8;
        for i in 0..self.seat_count {
            if self.players[i as usize].influence > 0 {
                count += 1;
                winner = Some(SeatId(i));
            }
        }
        if count == 1 {
            winner
        } else {
            None
        }
    }

    fn alive(&self, seat: SeatId) -> bool {
        seat.idx() < self.seat_count as usize && self.players[seat.idx()].influence > 0
    }

    fn pending_mask(&self, exclude: SeatId) -> u8 {
        let mut mask = 0u8;
        for i in 0..self.seat_count {
            if i != exclude.0 && self.players[i as usize].influence > 0 {
                mask |= 1 << i;
            }
        }
        mask
    }

    fn next_living(&self, from: SeatId) -> SeatId {
        let n = self.seat_count.max(1);
        for step in 1..=n {
            let i = (from.0 + step) % n;
            if self.players[i as usize].influence > 0 {
                return SeatId(i);
            }
        }
        from
    }

    fn end_turn(&mut self) {
        if let Some(winner) = self.living_winner() {
            self.phase = Phase::GameOver { winner };
            return;
        }
        let actor = self.next_living(self.actor);
        self.actor = actor;
        self.turn = self.turn.saturating_add(1);
        self.phase = Phase::AwaitAction { actor };
        self.challenge_resolutions = 0;
        self.block_resolutions = 0;
    }

    fn lose_influence(&mut self, seat: SeatId) {
        if !self.alive(seat) {
            return;
        }
        self.players[seat.idx()].influence = self.players[seat.idx()].influence.saturating_sub(1);
        if self.players[seat.idx()].influence == 0 {
            self.treasury = self.treasury.saturating_add(self.players[seat.idx()].coins);
            self.players[seat.idx()].coins = 0;
        }
    }

    fn take_treasury(&mut self, seat: SeatId, amount: u8) {
        let taken = amount.min(self.treasury);
        self.treasury -= taken;
        self.players[seat.idx()].coins = self.players[seat.idx()].coins.saturating_add(taken);
    }

    fn resolve_action(&mut self, actor: SeatId, action: ActionKind) {
        if let Some(winner) = self.living_winner() {
            self.phase = Phase::GameOver { winner };
            return;
        }
        if !self.alive(actor) {
            self.end_turn();
            return;
        }
        match action {
            ActionKind::Income => self.take_treasury(actor, 1),
            ActionKind::Tax => self.take_treasury(actor, 3),
            ActionKind::ForeignAid => self.take_treasury(actor, 2),
        }
        self.end_turn();
    }

    fn open_block_or_resolve(&mut self, actor: SeatId, action: ActionKind) {
        if let Some(winner) = self.living_winner() {
            self.phase = Phase::GameOver { winner };
            return;
        }
        if matches!(action, ActionKind::ForeignAid) {
            let pending = self.pending_mask(actor);
            if pending != 0 {
                self.window_id = self.window_id.saturating_add(1);
                self.block_resolutions = 0;
                self.phase = Phase::AwaitBlock {
                    actor,
                    pending,
                    action,
                };
                return;
            }
        }
        self.resolve_action(actor, action);
    }

    fn open_challenge_or_continue(&mut self, actor: SeatId, action: ActionKind) {
        if let Some(winner) = self.living_winner() {
            self.phase = Phase::GameOver { winner };
            return;
        }
        let claimed = matches!(action, ActionKind::Tax);
        if claimed {
            let pending = self.pending_mask(actor);
            if pending != 0 {
                self.window_id = self.window_id.saturating_add(1);
                self.challenge_resolutions = 0;
                self.phase = Phase::AwaitActionChallenge {
                    actor,
                    pending,
                    action,
                };
                return;
            }
        }
        self.open_block_or_resolve(actor, action);
    }

    pub fn apply(
        &mut self,
        seat: SeatId,
        cmd: GameCmd,
        single_resolution: bool,
    ) -> Result<(), ApplyErr> {
        if matches!(self.phase, Phase::GameOver { .. }) {
            return Err(ApplyErr::GameOver);
        }
        if seat.idx() >= self.seat_count as usize {
            return Err(ApplyErr::WrongPhase);
        }
        if !self.alive(seat) {
            return Err(ApplyErr::Eliminated);
        }
        match cmd {
            GameCmd::Income => self.apply_open(seat, ActionKind::Income),
            GameCmd::Tax => self.apply_open(seat, ActionKind::Tax),
            GameCmd::ForeignAid => self.apply_open(seat, ActionKind::ForeignAid),
            GameCmd::Challenge => self.apply_challenge(seat, single_resolution),
            GameCmd::Pass => self.apply_pass(seat),
            GameCmd::Block => self.apply_block(seat, single_resolution),
            GameCmd::Prove => self.apply_prove(seat),
            GameCmd::Concede => self.apply_concede(seat),
        }
    }

    fn apply_open(&mut self, seat: SeatId, action: ActionKind) -> Result<(), ApplyErr> {
        match self.phase {
            Phase::AwaitAction { actor } if actor == seat => {
                self.open_challenge_or_continue(actor, action);
                Ok(())
            }
            Phase::AwaitAction { .. } => Err(ApplyErr::NotActor),
            _ => Err(ApplyErr::WrongPhase),
        }
    }

    fn apply_challenge(&mut self, seat: SeatId, single_resolution: bool) -> Result<(), ApplyErr> {
        match self.phase {
            Phase::AwaitActionChallenge {
                actor,
                pending,
                action,
            } => {
                if actor == seat {
                    return Err(ApplyErr::CannotChallengeSelf);
                }
                if pending & (1 << seat.0) == 0 {
                    return Err(ApplyErr::AlreadyResponded);
                }
                self.challenge_resolutions = self.challenge_resolutions.saturating_add(1);
                self.phase = Phase::AwaitProve {
                    claimant: actor,
                    challenger: seat,
                    source_block: false,
                    action,
                    actor,
                };
                Ok(())
            }
            Phase::AwaitBlockChallenge {
                actor,
                blocker,
                pending,
                action,
            } => {
                if blocker == seat {
                    return Err(ApplyErr::CannotChallengeSelf);
                }
                if pending & (1 << seat.0) == 0 {
                    return Err(ApplyErr::AlreadyResponded);
                }
                self.challenge_resolutions = self.challenge_resolutions.saturating_add(1);
                self.phase = Phase::AwaitProve {
                    claimant: blocker,
                    challenger: seat,
                    source_block: true,
                    action,
                    actor,
                };
                Ok(())
            }
            Phase::AwaitProve {
                claimant,
                source_block,
                action,
                actor,
                ..
            } if !single_resolution => {
                // Mutation: a second challenge re-resolves the same window.
                if claimant == seat {
                    return Err(ApplyErr::CannotChallengeSelf);
                }
                self.challenge_resolutions = self.challenge_resolutions.saturating_add(1);
                self.phase = Phase::AwaitProve {
                    claimant,
                    challenger: seat,
                    source_block,
                    action,
                    actor,
                };
                Ok(())
            }
            _ => Err(ApplyErr::WrongPhase),
        }
    }

    fn apply_pass(&mut self, seat: SeatId) -> Result<(), ApplyErr> {
        match self.phase {
            Phase::AwaitActionChallenge {
                actor,
                pending,
                action,
            } => {
                if actor == seat {
                    return Err(ApplyErr::CannotChallengeSelf);
                }
                if pending & (1 << seat.0) == 0 {
                    return Err(ApplyErr::AlreadyResponded);
                }
                let next = pending & !(1 << seat.0);
                if next == 0 {
                    self.open_block_or_resolve(actor, action);
                } else {
                    self.phase = Phase::AwaitActionChallenge {
                        actor,
                        pending: next,
                        action,
                    };
                }
                Ok(())
            }
            Phase::AwaitBlock { actor, pending, action } => {
                if pending & (1 << seat.0) == 0 {
                    return Err(ApplyErr::NotEligibleToBlock);
                }
                let next = pending & !(1 << seat.0);
                if next == 0 {
                    self.resolve_action(actor, action);
                } else {
                    self.phase = Phase::AwaitBlock {
                        actor,
                        pending: next,
                        action,
                    };
                }
                Ok(())
            }
            Phase::AwaitBlockChallenge {
                actor,
                blocker,
                pending,
                action,
            } => {
                if blocker == seat {
                    return Err(ApplyErr::CannotChallengeSelf);
                }
                if pending & (1 << seat.0) == 0 {
                    return Err(ApplyErr::AlreadyResponded);
                }
                let next = pending & !(1 << seat.0);
                if next == 0 {
                    // Unchallenged block succeeds and cancels the action.
                    self.end_turn();
                } else {
                    self.phase = Phase::AwaitBlockChallenge {
                        actor,
                        blocker,
                        pending: next,
                        action,
                    };
                }
                Ok(())
            }
            _ => Err(ApplyErr::WrongPhase),
        }
    }

    fn apply_block(&mut self, seat: SeatId, single_resolution: bool) -> Result<(), ApplyErr> {
        match self.phase {
            Phase::AwaitBlock {
                actor,
                pending,
                action,
            } => {
                if pending & (1 << seat.0) == 0 {
                    return Err(ApplyErr::NotEligibleToBlock);
                }
                self.block_resolutions = self.block_resolutions.saturating_add(1);
                let challenge_pending = self.pending_mask(seat);
                if challenge_pending == 0 {
                    self.end_turn();
                } else {
                    self.window_id = self.window_id.saturating_add(1);
                    self.challenge_resolutions = 0;
                    self.phase = Phase::AwaitBlockChallenge {
                        actor,
                        blocker: seat,
                        pending: challenge_pending,
                        action,
                    };
                }
                Ok(())
            }
            Phase::AwaitBlockChallenge {
                actor,
                action,
                ..
            } if !single_resolution => {
                self.block_resolutions = self.block_resolutions.saturating_add(1);
                let challenge_pending = self.pending_mask(seat);
                self.phase = Phase::AwaitBlockChallenge {
                    actor,
                    blocker: seat,
                    pending: challenge_pending,
                    action,
                };
                Ok(())
            }
            _ => Err(ApplyErr::WrongPhase),
        }
    }

    fn apply_prove(&mut self, seat: SeatId) -> Result<(), ApplyErr> {
        match self.phase {
            Phase::AwaitProve {
                claimant,
                challenger,
                source_block,
                action,
                actor,
            } if claimant == seat => {
                // Abstract prove: the claim stands and the challenger loses influence.
                self.lose_influence(challenger);
                if let Some(winner) = self.living_winner() {
                    self.phase = Phase::GameOver { winner };
                    return Ok(());
                }
                if source_block {
                    // Failed challenge of a block: the block stands.
                    self.end_turn();
                } else {
                    self.open_block_or_resolve(actor, action);
                }
                Ok(())
            }
            Phase::AwaitProve { .. } => Err(ApplyErr::NotActor),
            _ => Err(ApplyErr::WrongPhase),
        }
    }

    fn apply_concede(&mut self, seat: SeatId) -> Result<(), ApplyErr> {
        match self.phase {
            Phase::AwaitProve {
                claimant,
                source_block,
                action,
                actor,
                ..
            } if claimant == seat => {
                self.lose_influence(claimant);
                if let Some(winner) = self.living_winner() {
                    self.phase = Phase::GameOver { winner };
                    return Ok(());
                }
                if source_block {
                    // Failed block claim: the original action continues.
                    self.open_block_or_resolve(actor, action);
                } else {
                    // Failed action claim: the action is cancelled.
                    self.end_turn();
                }
                Ok(())
            }
            Phase::AwaitProve { .. } => Err(ApplyErr::NotActor),
            _ => Err(ApplyErr::WrongPhase),
        }
    }
}

fn phase_tag(phase: Phase) -> u8 {
    match phase {
        Phase::Lobby => 0,
        Phase::AwaitAction { .. } => 1,
        Phase::AwaitActionChallenge { .. } => 2,
        Phase::AwaitProve { .. } => 3,
        Phase::AwaitBlock { .. } => 4,
        Phase::AwaitBlockChallenge { .. } => 5,
        Phase::GameOver { .. } => 6,
    }
}

pub fn pending_contains(pending: u8, seat: SeatId) -> bool {
    pending & (1 << seat.0) != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_challenge_wins_and_second_is_rejected() {
        let mut game = Game::new(3);
        game.apply(SeatId(0), GameCmd::Tax, true).unwrap();
        game.apply(SeatId(1), GameCmd::Challenge, true).unwrap();
        assert!(matches!(game.phase, Phase::AwaitProve { challenger, .. } if challenger == SeatId(1)));
        assert_eq!(
            game.apply(SeatId(2), GameCmd::Challenge, true),
            Err(ApplyErr::WrongPhase)
        );
        assert_eq!(game.challenge_resolutions, 1);
    }

    #[test]
    fn disabled_single_resolution_allows_second_challenge() {
        let mut game = Game::new(3);
        game.apply(SeatId(0), GameCmd::Tax, false).unwrap();
        game.apply(SeatId(1), GameCmd::Challenge, false).unwrap();
        game.apply(SeatId(2), GameCmd::Challenge, false).unwrap();
        assert_eq!(game.challenge_resolutions, 2);
        assert!(matches!(
            game.phase,
            Phase::AwaitProve { challenger, .. } if challenger == SeatId(2)
        ));
    }

    #[test]
    fn concede_can_finish_two_player_game() {
        let mut game = Game::new(2);
        game.apply(SeatId(0), GameCmd::Tax, true).unwrap();
        game.apply(SeatId(1), GameCmd::Challenge, true).unwrap();
        game.apply(SeatId(0), GameCmd::Concede, true).unwrap();
        assert!(matches!(game.phase, Phase::GameOver { winner } if winner == SeatId(1)));
    }
}
