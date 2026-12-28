//! Hidden-card beliefs from public information and the viewer's own hand.
//!
//! The tracker never reads another player's face-down cards. Remaining copies
//! come from the 15-card multiset minus public reveals minus the viewer's hand.

use coup_table::{Observation, PublicEvent, Role, COPIES, ROLE_COUNT};

#[derive(Clone, Debug)]
pub struct ClaimRecord {
    pub claims: [u16; ROLE_COUNT],
    pub unchallenged: [u16; ROLE_COUNT],
    pub proved: [u16; ROLE_COUNT],
    pub failed: [u16; ROLE_COUNT],
    pub blocks: [u16; ROLE_COUNT],
}

impl ClaimRecord {
    fn new() -> Self {
        Self {
            claims: [0; ROLE_COUNT],
            unchallenged: [0; ROLE_COUNT],
            proved: [0; ROLE_COUNT],
            failed: [0; ROLE_COUNT],
            blocks: [0; ROLE_COUNT],
        }
    }
}

#[derive(Clone, Debug)]
pub struct Belief {
    pub viewer: u8,
    pub remaining: [u8; ROLE_COUNT],
    pub unknown_slots: u8,
    pub records: Vec<ClaimRecord>,
    pub own: [u8; ROLE_COUNT],
}

impl Belief {
    pub fn from_observation(obs: &Observation) -> Self {
        let mut remaining = [COPIES; ROLE_COUNT];
        let mut own = [0u8; ROLE_COUNT];
        for card in &obs.own_cards {
            remaining[card.idx()] = remaining[card.idx()].saturating_sub(1);
            own[card.idx()] += 1;
        }
        for player in &obs.players {
            for card in &player.revealed {
                remaining[card.idx()] = remaining[card.idx()].saturating_sub(1);
            }
        }

        let mut unknown_slots = obs.deck_size;
        for (i, player) in obs.players.iter().enumerate() {
            if i as u8 != obs.viewer {
                unknown_slots = unknown_slots.saturating_add(player.live);
            }
        }

        let mut records = vec![ClaimRecord::new(); obs.n as usize];
        let mut pending_claim: Option<(u8, Role, bool)> = None;
        for event in &obs.log {
            match *event {
                PublicEvent::Act { actor, action } => {
                    if let Some(role) = action.claim() {
                        records[actor as usize].claims[role.idx()] += 1;
                        pending_claim = Some((actor, role, false));
                    } else {
                        pending_claim = None;
                    }
                }
                PublicEvent::Block { player, role } => {
                    records[player as usize].claims[role.idx()] += 1;
                    records[player as usize].blocks[role.idx()] += 1;
                    pending_claim = Some((player, role, true));
                }
                PublicEvent::Challenge { .. } => {
                    if let Some((_, _, challenged)) = pending_claim.as_mut() {
                        *challenged = true;
                    }
                }
                PublicEvent::Prove { player, role } => {
                    records[player as usize].proved[role.idx()] += 1;
                    pending_claim = None;
                }
                PublicEvent::Concede { player, role } => {
                    records[player as usize].failed[role.idx()] += 1;
                    pending_claim = None;
                }
                PublicEvent::Pass { .. } => {}
                PublicEvent::Exchange { .. }
                | PublicEvent::Reveal { .. }
                | PublicEvent::Start { .. }
                | PublicEvent::Win { .. } => {
                    pending_claim = None;
                }
            }
        }
        if let Some((player, role, challenged)) = pending_claim {
            if !challenged {
                records[player as usize].unchallenged[role.idx()] += 1;
            }
        } else {
            mark_resolved_unchallenged(obs, &mut records);
        }

        Self {
            viewer: obs.viewer,
            remaining,
            unknown_slots,
            records,
            own,
        }
    }

    pub fn remaining_of(&self, role: Role) -> u8 {
        self.remaining[role.idx()]
    }

    pub fn holds(&self, role: Role) -> bool {
        self.own[role.idx()] > 0
    }

    /// Probability that `player` currently holds at least one copy of `role`.
    pub fn prob_holds(&self, obs: &Observation, player: u8, role: Role) -> f64 {
        if player == self.viewer {
            return if self.holds(role) { 1.0 } else { 0.0 };
        }
        let live = obs.players[player as usize].live;
        if live == 0 {
            return 0.0;
        }
        let copies = self.remaining[role.idx()] as f64;
        if copies <= 0.0 || self.unknown_slots == 0 {
            return 0.0;
        }
        let slots = self.unknown_slots as f64;
        let p_miss_one = ((slots - copies) / slots).clamp(0.0, 1.0);
        let mut p_none = 1.0;
        for k in 0..live {
            let denom = (slots - k as f64).max(1.0);
            p_none *= ((slots - copies - k as f64) / denom).clamp(0.0, 1.0);
        }
        let mut p = (1.0 - p_none).clamp(0.0, 1.0);

        let rec = &self.records[player as usize];
        let idx = role.idx();
        if rec.proved[idx] > 0 {
            p = (p + 0.18 * rec.proved[idx] as f64).min(0.92);
        }
        if rec.unchallenged[idx] + rec.claims[idx] > 0 {
            p = (p + 0.10 * rec.unchallenged[idx] as f64 + 0.04 * rec.claims[idx] as f64).min(0.95);
        }
        if rec.failed[idx] > 0 {
            p *= 0.45_f64.powi(rec.failed[idx] as i32);
        }
        let _ = p_miss_one;
        p.clamp(0.0, 1.0)
    }

    /// Sample a determinization of unknown cards. `out_hands[p]` is filled for
    /// every player. The viewer's known cards stay fixed.
    pub fn sample_hands(
        &self,
        obs: &Observation,
        rng: &mut coup_table::Rng,
        out_hands: &mut [Vec<Role>; 6],
        out_deck: &mut Vec<Role>,
    ) {
        let mut pool = Vec::with_capacity(self.unknown_slots as usize);
        for role in Role::ALL {
            for _ in 0..self.remaining[role.idx()] {
                pool.push(role);
            }
        }
        rng.shuffle(&mut pool);
        let mut cursor = 0usize;
        for p in 0..obs.n {
            out_hands[p as usize].clear();
            if p == obs.viewer {
                out_hands[p as usize].extend_from_slice(&obs.own_cards);
            } else {
                let live = obs.players[p as usize].live as usize;
                for _ in 0..live {
                    if cursor < pool.len() {
                        out_hands[p as usize].push(pool[cursor]);
                        cursor += 1;
                    }
                }
            }
        }
        out_deck.clear();
        out_deck.extend_from_slice(&pool[cursor..]);
    }
}

fn mark_resolved_unchallenged(obs: &Observation, records: &mut [ClaimRecord]) {
    // Walk the log again and credit claims that closed without a challenge.
    let mut open: Option<(u8, Role)> = None;
    let mut challenged = false;
    for event in &obs.log {
        match *event {
            PublicEvent::Act { actor, action } => {
                close_open(records, open, challenged);
                open = action.claim().map(|role| (actor, role));
                challenged = false;
            }
            PublicEvent::Block { player, role } => {
                close_open(records, open, challenged);
                open = Some((player, role));
                challenged = false;
            }
            PublicEvent::Challenge { .. } => challenged = true,
            PublicEvent::Prove { .. } | PublicEvent::Concede { .. } => {
                open = None;
                challenged = false;
            }
            PublicEvent::Pass { .. } => {}
            _ => {
                close_open(records, open, challenged);
                open = None;
                challenged = false;
            }
        }
    }
}

fn close_open(records: &mut [ClaimRecord], open: Option<(u8, Role)>, challenged: bool) {
    if let Some((player, role)) = open {
        if !challenged {
            records[player as usize].unchallenged[role.idx()] += 1;
        }
    }
}
