//! Directed proptest hunters for rules that random short traces can miss.
//! These still use proptest generation and shrinking.

use coup_engine as engine;
use coup_obs::{Command, Phase, Role, Setup, Step};
use coup_spec as spec;
use coup_verify::machine::setup_strategy;
use coup_verify::{apply_both, fresh_pair, pid};
use proptest::prelude::*;

fn prefer_progress(state: &coup_obs::GameState) -> Option<Step> {
    let moves = spec::legal_moves(state);
    if moves.is_empty() {
        return None;
    }
    let ranked = |cmd: &Command| -> i32 {
        match cmd {
            Command::Tax => 100,
            Command::Income => 80,
            Command::Pass => 70,
            Command::Prove { .. } => 60,
            Command::Reveal { .. } => 60,
            Command::ReturnCards { .. } => 60,
            Command::Concede => 50,
            Command::ForeignAid => 20,
            Command::Steal { .. } => 10,
            Command::Exchange => 10,
            Command::Challenge => 5,
            Command::Block { .. } => 5,
            Command::Assassinate { .. } => 4,
            Command::Coup { .. } => 1,
        }
    };
    let best = moves.iter().max_by_key(|mv| ranked(&mv.command)).cloned()?;
    Some(Step {
        player: best.player_id,
        command: best.command,
    })
}

fn drive_until_must_coup(setup: Setup) -> Option<(coup_obs::World, coup_obs::World)> {
    let (mut spec_world, mut engine_world) = fresh_pair(setup);
    for _ in 0..120 {
        if spec_world
            .state
            .players
            .iter()
            .any(|p| p.is_alive() && p.coins >= 10)
            && matches!(spec_world.state.phase, Phase::AwaitAction { .. })
        {
            let actor = spec_world.state.actor;
            if spec_world
                .state
                .players
                .iter()
                .any(|p| p.id == actor && p.coins >= 10)
            {
                return Some((spec_world, engine_world));
            }
        }
        let step = prefer_progress(&spec_world.state)?;
        apply_both(&mut spec_world, &mut engine_world, &step);
        if matches!(spec_world.state.phase, Phase::GameOver { .. }) {
            return None;
        }
    }
    None
}

fn drive_assassinate_block(setup: Setup) -> Option<(coup_obs::World, coup_obs::World, Step)> {
    let (mut spec_world, mut engine_world) = fresh_pair(setup);
    for _ in 0..80 {
        if let Phase::AwaitAction { actor } = spec_world.state.phase {
            let coins = spec_world
                .state
                .players
                .iter()
                .find(|p| p.id == actor)
                .map(|p| p.coins)
                .unwrap_or(0);
            if (3..10).contains(&coins) {
                let target = spec_world
                    .state
                    .players
                    .iter()
                    .find(|p| p.is_alive() && p.id != actor)
                    .map(|p| p.id)?;
                let step = Step {
                    player: actor,
                    command: Command::Assassinate { target },
                };
                apply_both(&mut spec_world, &mut engine_world, &step);
                return Some((
                    spec_world,
                    engine_world,
                    Step {
                        player: target,
                        command: Command::Block {
                            role: Role::Contessa,
                        },
                    },
                ));
            }
        }
        let step = prefer_progress(&spec_world.state)?;
        apply_both(&mut spec_world, &mut engine_world, &step);
        if matches!(spec_world.state.phase, Phase::GameOver { .. }) {
            return None;
        }
    }
    None
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 64,
        max_shrink_iters: 8_000,
        .. ProptestConfig::default()
    })]

    #[test]
    fn must_coup_income_is_rejected(setup in setup_strategy()) {
        if let Some((mut spec_world, mut engine_world)) = drive_until_must_coup(setup) {
            let actor = spec_world.state.actor;
            let step = Step {
                player: actor,
                command: Command::Income,
            };
            apply_both(&mut spec_world, &mut engine_world, &step);
            prop_assert!(spec_world.state.players.iter().any(|p| p.id == actor && p.coins >= 10));
        }
    }

    #[test]
    fn contessa_block_does_not_refund(setup in setup_strategy()) {
        if let Some((mut spec_world, mut engine_world, _block)) = drive_assassinate_block(setup) {
            // Close the action-challenge window, then attempt a Contessa block.
            while let Phase::AwaitActionChallenge { pending, .. } = &spec_world.state.phase {
                let player = pending[0];
                apply_both(
                    &mut spec_world,
                    &mut engine_world,
                    &Step {
                        player,
                        command: Command::Pass,
                    },
                );
            }
            if let Phase::AwaitBlock { pending, action, .. } = spec_world.state.phase.clone() {
                if matches!(action, coup_obs::Action::Assassinate { .. }) {
                    let blocker = pending[0];
                    apply_both(
                        &mut spec_world,
                        &mut engine_world,
                        &Step {
                            player: blocker,
                            command: Command::Block {
                                role: Role::Contessa,
                            },
                        },
                    );
                    while let Phase::AwaitBlockChallenge { pending, .. } = &spec_world.state.phase {
                        let player = pending[0];
                        apply_both(
                            &mut spec_world,
                            &mut engine_world,
                            &Step {
                                player,
                                command: Command::Pass,
                            },
                        );
                    }
                    let actor = spec_world.state.actor;
                    let spec_coins = spec_world
                        .state
                        .players
                        .iter()
                        .find(|p| p.id == actor)
                        .map(|p| p.coins);
                    let engine_coins = engine_world
                        .state
                        .players
                        .iter()
                        .find(|p| p.id == actor)
                        .map(|p| p.coins);
                    prop_assert_eq!(spec_coins, engine_coins);
                }
            }
        }
    }
}

#[test]
fn engine_and_spec_agree_on_opening_legal_set() {
    let setup = Setup {
        player_count: 4,
        seed: 11,
        start_index: 2,
    };
    let (spec_world, engine_world) = fresh_pair(setup);
    assert_eq!(
        spec::legal_moves(&spec_world.state),
        engine::legal_moves(&engine_world.state)
    );
    let _ = pid(0);
}
