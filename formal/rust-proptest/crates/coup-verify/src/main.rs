use coup_verify::machine::{DifferentialTest, LegalDifferentialTest};
use coup_verify::COVERAGE;
use proptest::test_runner::{Config, TestRunner};
use proptest_state_machine::{ReferenceStateMachine, StateMachineTest};
use std::env;
use std::time::Instant;

fn parse_cases() -> (u32, u32) {
    let mut legal = 40_000u32;
    let mut mixed = 60_000u32;
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--legal" => {
                legal = args
                    .next()
                    .expect("--legal N")
                    .parse()
                    .expect("legal cases");
            }
            "--mixed" => {
                mixed = args
                    .next()
                    .expect("--mixed N")
                    .parse()
                    .expect("mixed cases");
            }
            "--cases" => {
                let total: u32 = args.next().expect("--cases N").parse().expect("cases");
                legal = total * 2 / 5;
                mixed = total - legal;
            }
            other => panic!("unknown arg {other}"),
        }
    }
    (legal, mixed)
}

fn run_machine<T>(name: &str, cases: u32, size: std::ops::Range<usize>)
where
    T: StateMachineTest,
    T::Reference: ReferenceStateMachine<State = coup_obs::World, Transition = coup_obs::Step>,
{
    let config = Config {
        cases,
        max_shrink_iters: 20_000,
        ..Config::default()
    };
    let mut runner = TestRunner::new(config);
    let strategy = <T::Reference as ReferenceStateMachine>::sequential_strategy(size);
    let started = Instant::now();
    runner
        .run(&strategy, |(initial, transitions, seen)| {
            T::test_sequential(Config::default(), initial, transitions, seen);
            Ok(())
        })
        .unwrap_or_else(|err| panic!("{name} failed: {err}"));
    eprintln!(
        "{name}: {cases} sequences in {:.2}s",
        started.elapsed().as_secs_f64()
    );
}

fn main() {
    let (legal, mixed) = parse_cases();
    let total = legal + mixed;
    assert!(
        total >= 100_000 || env::var("FV_ALLOW_SMALL").ok().as_deref() == Some("1"),
        "need 100000+ sequences, got {total}"
    );
    let started = Instant::now();
    run_machine::<LegalDifferentialTest>("legal-differential", legal, 8..48);
    run_machine::<DifferentialTest>("mixed-differential", mixed, 8..56);
    let snap = COVERAGE.snapshot();
    println!(
        "{{\n  \"ok\": true,\n  \"sequences\": {},\n  \"legalCases\": {legal},\n  \"mixedCases\": {mixed},\n  \"transitions\": {},\n  \"accepted\": {},\n  \"rejected\": {},\n  \"players\": {{\"2\": {}, \"3\": {}, \"4\": {}, \"5\": {}, \"6\": {}}},\n  \"actions\": {{\"income\": {}, \"foreignAid\": {}, \"coup\": {}, \"tax\": {}, \"assassinate\": {}, \"steal\": {}, \"exchange\": {}}},\n  \"challenges\": {},\n  \"blocks\": {},\n  \"exchangeReturns\": {},\n  \"doubleLossWindows\": {},\n  \"gamesFinished\": {},\n  \"elapsedMs\": {}\n}}",
        snap.sequences,
        snap.transitions,
        snap.accepted,
        snap.rejected,
        snap.players[0],
        snap.players[1],
        snap.players[2],
        snap.players[3],
        snap.players[4],
        snap.income,
        snap.foreign_aid,
        snap.coup,
        snap.tax,
        snap.assassinate,
        snap.steal,
        snap.exchange,
        snap.challenges,
        snap.blocks,
        snap.exchange_returns,
        snap.double_loss_windows,
        snap.games_finished,
        started.elapsed().as_millis()
    );
}
