//! Differential checker: spec δ vs engine δ, plus invariants.

use coup_engine as engine;
use coup_obs::{
    canonical_state, hidden_card_ids, projection_json, ApplyResult, Command, GameState, LegalMove,
    Phase, PlayerId, Setup, Step, World,
};
use coup_spec as spec;
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicU64, Ordering};

pub mod machine;

#[derive(Default)]
pub struct Coverage {
    pub sequences: AtomicU64,
    pub transitions: AtomicU64,
    pub accepted: AtomicU64,
    pub rejected: AtomicU64,
    pub players: [AtomicU64; 7],
    pub actions: [AtomicU64; 7],
    pub challenges: AtomicU64,
    pub blocks: AtomicU64,
    pub exchanges: AtomicU64,
    pub double_loss_windows: AtomicU64,
    pub games_finished: AtomicU64,
}

impl Coverage {
    pub fn record_setup(&self, setup: &Setup) {
        self.sequences.fetch_add(1, Ordering::Relaxed);
        let idx = setup.player_count as usize;
        if idx < self.players.len() {
            self.players[idx].fetch_add(1, Ordering::Relaxed);
        }
    }

    pub fn record_step(&self, before: &GameState, step: &Step, accepted: bool) {
        self.transitions.fetch_add(1, Ordering::Relaxed);
        if accepted {
            self.accepted.fetch_add(1, Ordering::Relaxed);
        } else {
            self.rejected.fetch_add(1, Ordering::Relaxed);
            return;
        }
        match &step.command {
            Command::Income => {
                self.actions[0].fetch_add(1, Ordering::Relaxed);
            }
            Command::ForeignAid => {
                self.actions[1].fetch_add(1, Ordering::Relaxed);
            }
            Command::Coup { .. } => {
                self.actions[2].fetch_add(1, Ordering::Relaxed);
            }
            Command::Tax => {
                self.actions[3].fetch_add(1, Ordering::Relaxed);
            }
            Command::Assassinate { .. } => {
                self.actions[4].fetch_add(1, Ordering::Relaxed);
            }
            Command::Steal { .. } => {
                self.actions[5].fetch_add(1, Ordering::Relaxed);
            }
            Command::Exchange => {
                self.actions[6].fetch_add(1, Ordering::Relaxed);
            }
            Command::Challenge => {
                self.challenges.fetch_add(1, Ordering::Relaxed);
            }
            Command::Block { .. } => {
                self.blocks.fetch_add(1, Ordering::Relaxed);
            }
            Command::ReturnCards { .. } => {
                self.exchanges.fetch_add(1, Ordering::Relaxed);
            }
            _ => {}
        }
        if matches!(
            before.phase,
            Phase::AwaitProve { .. } | Phase::AwaitLoseInfluence { .. }
        ) && matches!(
            before.phase,
            Phase::AwaitProve {
                action: coup_obs::Action::Assassinate { .. },
                ..
            } | Phase::AwaitLoseInfluence { .. }
        ) {
            if let Phase::AwaitProve {
                action: coup_obs::Action::Assassinate { target },
                challenger,
                ..
            } = &before.phase
            {
                if target == challenger {
                    self.double_loss_windows.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
    }

    pub fn snapshot(&self) -> CoverageSnapshot {
        CoverageSnapshot {
            sequences: self.sequences.load(Ordering::Relaxed),
            transitions: self.transitions.load(Ordering::Relaxed),
            accepted: self.accepted.load(Ordering::Relaxed),
            rejected: self.rejected.load(Ordering::Relaxed),
            players: [
                self.players[2].load(Ordering::Relaxed),
                self.players[3].load(Ordering::Relaxed),
                self.players[4].load(Ordering::Relaxed),
                self.players[5].load(Ordering::Relaxed),
                self.players[6].load(Ordering::Relaxed),
            ],
            income: self.actions[0].load(Ordering::Relaxed),
            foreign_aid: self.actions[1].load(Ordering::Relaxed),
            coup: self.actions[2].load(Ordering::Relaxed),
            tax: self.actions[3].load(Ordering::Relaxed),
            assassinate: self.actions[4].load(Ordering::Relaxed),
            steal: self.actions[5].load(Ordering::Relaxed),
            exchange: self.actions[6].load(Ordering::Relaxed),
            challenges: self.challenges.load(Ordering::Relaxed),
            blocks: self.blocks.load(Ordering::Relaxed),
            exchange_returns: self.exchanges.load(Ordering::Relaxed),
            double_loss_windows: self.double_loss_windows.load(Ordering::Relaxed),
            games_finished: self.games_finished.load(Ordering::Relaxed),
        }
    }
}

#[derive(Clone, Debug)]
pub struct CoverageSnapshot {
    pub sequences: u64,
    pub transitions: u64,
    pub accepted: u64,
    pub rejected: u64,
    pub players: [u64; 5],
    pub income: u64,
    pub foreign_aid: u64,
    pub coup: u64,
    pub tax: u64,
    pub assassinate: u64,
    pub steal: u64,
    pub exchange: u64,
    pub challenges: u64,
    pub blocks: u64,
    pub exchange_returns: u64,
    pub double_loss_windows: u64,
    pub games_finished: u64,
}

pub static COVERAGE: Coverage = Coverage {
    sequences: AtomicU64::new(0),
    transitions: AtomicU64::new(0),
    accepted: AtomicU64::new(0),
    rejected: AtomicU64::new(0),
    players: [
        AtomicU64::new(0),
        AtomicU64::new(0),
        AtomicU64::new(0),
        AtomicU64::new(0),
        AtomicU64::new(0),
        AtomicU64::new(0),
        AtomicU64::new(0),
    ],
    actions: [
        AtomicU64::new(0),
        AtomicU64::new(0),
        AtomicU64::new(0),
        AtomicU64::new(0),
        AtomicU64::new(0),
        AtomicU64::new(0),
        AtomicU64::new(0),
    ],
    challenges: AtomicU64::new(0),
    blocks: AtomicU64::new(0),
    exchanges: AtomicU64::new(0),
    double_loss_windows: AtomicU64::new(0),
    games_finished: AtomicU64::new(0),
};

fn move_key(mv: &LegalMove) -> String {
    format!("{}:{:?}", mv.player_id, mv.command)
}

fn legal_set(moves: Vec<LegalMove>) -> BTreeSet<String> {
    moves.iter().map(move_key).collect()
}

pub fn assert_hidden_info_engine(state: &GameState) {
    for player in &state.players {
        if let Some(leaked) = engine::projection_contains_hidden(state, player.id) {
            panic!(
                "card leak: {} saw hidden card {leaked} in phase {}",
                player.id,
                state.phase.kind_name()
            );
        }
        let projected = engine::project_state_for_player(state, player.id);
        let json = projection_json(&projected);
        for hidden in hidden_card_ids(state, player.id) {
            let needle = format!("\"{hidden}\"");
            assert!(
                !json.contains(&needle),
                "projection JSON leaked {hidden} to {}",
                player.id
            );
        }
        let own = state
            .players
            .iter()
            .find(|p| p.id == player.id)
            .expect("player");
        for card in &own.influences {
            let needle = format!("\"{}\"", card.id_str());
            assert!(
                json.contains(&needle),
                "viewer {} cannot see own card {}",
                player.id,
                card.id_str()
            );
        }
    }
}

pub fn assert_hidden_info_spec(state: &GameState) {
    for player in &state.players {
        let projected = spec::project_state_for_player(state, player.id);
        let json = projection_json(&projected);
        for hidden in hidden_card_ids(state, player.id) {
            let needle = format!("\"{hidden}\"");
            assert!(
                !json.contains(&needle),
                "spec projection leaked {hidden} to {}",
                player.id
            );
        }
    }
}

pub fn check_world_invariants(spec_world: &World, engine_world: &World) {
    if spec_world.state != engine_world.state {
        panic!(
            "state divergence\nSPEC:\n{}\nENGINE:\n{}",
            canonical_state(&spec_world.state),
            canonical_state(&engine_world.state)
        );
    }
    if spec_world.rng != engine_world.rng {
        panic!(
            "rng divergence spec={} engine={}",
            spec_world.rng.state(),
            engine_world.rng.state()
        );
    }
    if let Some(failure) = spec::check_invariants(&spec_world.state) {
        panic!("spec invariant {}: {}", failure.code, failure.message);
    }
    if let Some(failure) = engine::check_invariants(&engine_world.state) {
        panic!("engine invariant {}: {}", failure.code, failure.message);
    }
    let spec_legal = legal_set(spec::legal_moves(&spec_world.state));
    let engine_legal = legal_set(engine::legal_moves(&engine_world.state));
    if spec_legal != engine_legal {
        panic!(
            "legal-move divergence\nspec={spec_legal:?}\nengine={engine_legal:?}\n{}",
            canonical_state(&spec_world.state)
        );
    }
    assert_hidden_info_spec(&spec_world.state);
    assert_hidden_info_engine(&engine_world.state);
}

pub fn apply_both(spec_world: &mut World, engine_world: &mut World, step: &Step) {
    let before = spec_world.state.clone();
    let spec_before_rng = spec_world.rng.clone();
    let engine_before_rng = engine_world.rng.clone();
    let spec_result: ApplyResult = spec::apply(
        &spec_world.state,
        step.player,
        &step.command,
        &mut spec_world.rng,
    );
    let engine_result: ApplyResult = engine::apply(
        &engine_world.state,
        step.player,
        &step.command,
        &mut engine_world.rng,
    );
    match (spec_result, engine_result) {
        (Ok(spec_state), Ok(engine_state)) => {
            spec_world.state = spec_state;
            engine_world.state = engine_state;
            COVERAGE.record_step(&before, step, true);
            if matches!(engine_world.state.phase, Phase::GameOver { .. })
                && !matches!(before.phase, Phase::GameOver { .. })
            {
                COVERAGE.games_finished.fetch_add(1, Ordering::Relaxed);
            }
            check_world_invariants(spec_world, engine_world);
        }
        (Err(spec_err), Err(engine_err)) => {
            if spec_err.code != engine_err.code {
                panic!(
                    "reject-code divergence on {} {:?}: spec={} engine={}\n{}",
                    step.player,
                    step.command,
                    spec_err.code.as_str(),
                    engine_err.code.as_str(),
                    canonical_state(&before)
                );
            }
            if spec_world.rng != spec_before_rng || engine_world.rng != engine_before_rng {
                panic!("rejected command mutated rng");
            }
            COVERAGE.record_step(&before, step, false);
            check_world_invariants(spec_world, engine_world);
        }
        (Ok(_), Err(engine_err)) => {
            panic!(
                "engine rejected a spec-legal command {} {:?}: {} {}\n{}",
                step.player,
                step.command,
                engine_err.code.as_str(),
                engine_err.message,
                canonical_state(&before)
            );
        }
        (Err(spec_err), Ok(_)) => {
            panic!(
                "engine accepted a spec-illegal command {} {:?}: spec rejected {} {}\n{}",
                step.player,
                step.command,
                spec_err.code.as_str(),
                spec_err.message,
                canonical_state(&before)
            );
        }
    }
}

pub fn fresh_pair(setup: Setup) -> (World, World) {
    let spec_world = spec::create_world(setup.clone());
    let engine_world = engine::create_world(setup);
    (spec_world, engine_world)
}

pub fn replay(setup: Setup, steps: &[Step]) -> (World, World) {
    let (mut spec_world, mut engine_world) = fresh_pair(setup);
    check_world_invariants(&spec_world, &engine_world);
    for step in steps {
        apply_both(&mut spec_world, &mut engine_world, step);
    }
    (spec_world, engine_world)
}

pub fn pid(n: u8) -> PlayerId {
    PlayerId(n)
}
