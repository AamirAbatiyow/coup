use coup_engine::{ProjectedCard, ProjectedPhase, ProjectedState, Role, COPIES_PER_ROLE, ROLES};

#[derive(Clone, Debug)]
pub struct Belief {
    pub remaining: [usize; 5],
}

impl Belief {
    pub fn from_view(view: &ProjectedState, viewer: &str) -> Self {
        let mut remaining = [COPIES_PER_ROLE; 5];
        for player in &view.players {
            for card in &player.revealed {
                remaining[coup_engine::role_index(card.role)] =
                    remaining[coup_engine::role_index(card.role)].saturating_sub(1);
            }
            if player.id == viewer {
                for card in &player.influences {
                    if let ProjectedCard::Visible { role, .. } = card {
                        remaining[coup_engine::role_index(*role)] =
                            remaining[coup_engine::role_index(*role)].saturating_sub(1);
                    }
                }
            }
        }
        if let ProjectedPhase::Exchange { actor, drawn, .. } = &view.phase {
            if actor == viewer {
                for card in drawn {
                    if let ProjectedCard::Visible { role, .. } = card {
                        remaining[coup_engine::role_index(*role)] =
                            remaining[coup_engine::role_index(*role)].saturating_sub(1);
                    }
                }
            }
        }
        Self { remaining }
    }

    pub fn unknown_copies(&self, role: Role) -> usize {
        self.remaining[coup_engine::role_index(role)]
    }

    pub fn sample_hidden_roles(&self, count: usize, rng: &mut impl FnMut() -> f64) -> Vec<Role> {
        let mut pool = Vec::new();
        for role in ROLES {
            for _ in 0..self.remaining[coup_engine::role_index(role)] {
                pool.push(role);
            }
        }
        for i in (1..pool.len()).rev() {
            let j = ((rng() * (i + 1) as f64).floor() as usize).min(i);
            pool.swap(i, j);
        }
        pool.truncate(count);
        pool
    }
}
