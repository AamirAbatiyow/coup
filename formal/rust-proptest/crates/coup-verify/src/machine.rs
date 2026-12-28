use crate::{apply_both, check_world_invariants, fresh_pair, COVERAGE};
use coup_obs::{Command, PlayerId, Role, Setup, Step, World, ROLES};
use coup_spec as spec;
use proptest::prelude::*;
use proptest::strategy::BoxedStrategy;
use proptest_state_machine::{ReferenceStateMachine, StateMachineTest};

pub fn setup_strategy() -> impl Strategy<Value = Setup> {
    (2u8..=6, any::<u32>(), 0u8..6).prop_map(|(player_count, seed, start_raw)| Setup {
        player_count,
        seed,
        start_index: start_raw % player_count,
    })
}

fn player_strategy(world: &World) -> BoxedStrategy<PlayerId> {
    let n = world.setup.player_count;
    prop_oneof![
        8 => (0..n).prop_map(PlayerId),
        1 => Just(PlayerId(99)),
        1 => (0..n).prop_map(PlayerId),
    ]
    .boxed()
}

fn target_strategy(world: &World) -> BoxedStrategy<PlayerId> {
    let n = world.setup.player_count;
    (0..n).prop_map(PlayerId).boxed()
}

fn role_strategy() -> BoxedStrategy<Role> {
    prop::sample::select(&ROLES[..]).boxed()
}

fn command_strategy(world: &World) -> BoxedStrategy<Command> {
    let target = target_strategy(world);
    prop_oneof![
        2 => Just(Command::Income),
        2 => Just(Command::ForeignAid),
        2 => target.clone().prop_map(|target| Command::Coup { target }),
        2 => Just(Command::Tax),
        2 => target.clone().prop_map(|target| Command::Assassinate { target }),
        2 => target.prop_map(|target| Command::Steal { target }),
        2 => Just(Command::Exchange),
        2 => Just(Command::Challenge),
        2 => Just(Command::Pass),
        2 => role_strategy().prop_map(|role| Command::Block { role }),
        1 => (0usize..4).prop_map(|influence_index| Command::Prove { influence_index }),
        1 => Just(Command::Concede),
        1 => (0usize..4).prop_map(|influence_index| Command::Reveal { influence_index }),
        1 => (0u8..16, 0u8..16).prop_map(|(a, b)| Command::ReturnCards { card_ids: [a, b] }),
    ]
    .boxed()
}

fn legal_step(world: &World) -> BoxedStrategy<Step> {
    let moves = spec::legal_moves(&world.state);
    if moves.is_empty() {
        return adversarial_step(world);
    }
    prop::sample::select(moves)
        .prop_map(|mv| Step {
            player: mv.player_id,
            command: mv.command,
        })
        .boxed()
}

fn adversarial_step(world: &World) -> BoxedStrategy<Step> {
    (player_strategy(world), command_strategy(world))
        .prop_map(|(player, command)| Step { player, command })
        .boxed()
}

fn probe_step(world: &World) -> BoxedStrategy<Step> {
    let actor = world.state.actor;
    let n = world.setup.player_count;
    let opponent = PlayerId((actor.0 + 1) % n);
    prop_oneof![
        2 => Just(Step {
            player: actor,
            command: Command::Income,
        }),
        2 => Just(Step {
            player: actor,
            command: Command::Tax,
        }),
        2 => Just(Step {
            player: actor,
            command: Command::Exchange,
        }),
        2 => Just(Step {
            player: actor,
            command: Command::ForeignAid,
        }),
        2 => Just(Step {
            player: actor,
            command: Command::Assassinate { target: opponent },
        }),
        2 => Just(Step {
            player: actor,
            command: Command::Steal { target: opponent },
        }),
        2 => Just(Step {
            player: actor,
            command: Command::Coup { target: opponent },
        }),
        2 => Just(Step {
            player: opponent,
            command: Command::Challenge,
        }),
        2 => Just(Step {
            player: opponent,
            command: Command::Block {
                role: Role::Contessa,
            },
        }),
        1 => Just(Step {
            player: opponent,
            command: Command::Pass,
        }),
        1 => Just(Step {
            player: actor,
            command: Command::Concede,
        }),
    ]
    .boxed()
}

fn mixed_step(world: &World) -> BoxedStrategy<Step> {
    prop_oneof![
        10 => legal_step(world),
        4 => probe_step(world),
        3 => adversarial_step(world),
    ]
    .boxed()
}

#[derive(Clone, Debug)]
pub struct LegalMachine;

impl ReferenceStateMachine for LegalMachine {
    type State = World;
    type Transition = Step;

    fn init_state() -> BoxedStrategy<Self::State> {
        setup_strategy().prop_map(spec::create_world).boxed()
    }

    fn transitions(state: &Self::State) -> BoxedStrategy<Self::Transition> {
        legal_step(state)
    }

    fn apply(mut state: Self::State, transition: &Self::Transition) -> Self::State {
        match spec::apply(
            &state.state,
            transition.player,
            &transition.command,
            &mut state.rng,
        ) {
            Ok(next) => {
                state.state = next;
                state
            }
            Err(_) => state,
        }
    }
}

#[derive(Clone, Debug)]
pub struct MixedMachine;

impl ReferenceStateMachine for MixedMachine {
    type State = World;
    type Transition = Step;

    fn init_state() -> BoxedStrategy<Self::State> {
        setup_strategy().prop_map(spec::create_world).boxed()
    }

    fn transitions(state: &Self::State) -> BoxedStrategy<Self::Transition> {
        mixed_step(state)
    }

    fn apply(mut state: Self::State, transition: &Self::Transition) -> Self::State {
        match spec::apply(
            &state.state,
            transition.player,
            &transition.command,
            &mut state.rng,
        ) {
            Ok(next) => {
                state.state = next;
                state
            }
            Err(_) => state,
        }
    }
}

pub struct DifferentialTest;

impl StateMachineTest for DifferentialTest {
    type SystemUnderTest = World;
    type Reference = MixedMachine;

    fn init_test(ref_state: &World) -> World {
        COVERAGE.record_setup(&ref_state.setup);
        let (_spec, engine) = fresh_pair(ref_state.setup.clone());
        check_world_invariants(ref_state, &engine);
        engine
    }

    fn apply(mut engine: World, ref_state: &World, transition: Step) -> World {
        // ref_state is the post-state. Re-apply from the engine's last agreed
        // state: after the previous step they were equal.
        let mut spec_before = engine.clone();
        apply_both(&mut spec_before, &mut engine, &transition);
        if spec_before.state != ref_state.state || spec_before.rng != ref_state.rng {
            panic!(
                "reference machine post-state mismatch after {:?}",
                transition
            );
        }
        engine
    }

    fn check_invariants(engine: &World, ref_state: &World) {
        check_world_invariants(ref_state, engine);
    }
}

pub struct LegalDifferentialTest;

impl StateMachineTest for LegalDifferentialTest {
    type SystemUnderTest = World;
    type Reference = LegalMachine;

    fn init_test(ref_state: &World) -> World {
        COVERAGE.record_setup(&ref_state.setup);
        let (_spec, engine) = fresh_pair(ref_state.setup.clone());
        check_world_invariants(ref_state, &engine);
        engine
    }

    fn apply(mut engine: World, ref_state: &World, transition: Step) -> World {
        let mut spec_world = engine.clone();
        apply_both(&mut spec_world, &mut engine, &transition);
        if spec_world.state != ref_state.state || spec_world.rng != ref_state.rng {
            panic!(
                "reference machine post-state mismatch after {:?}",
                transition
            );
        }
        engine
    }

    fn check_invariants(engine: &World, ref_state: &World) {
        check_world_invariants(ref_state, engine);
    }
}
