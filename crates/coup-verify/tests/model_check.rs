use coup_verify::check::{check_state, Invariant};
use coup_verify::explore::{explore_bfs, explore_dfs, ExploreConfig};
use coup_verify::model::{Phase, Role};
use coup_verify::scenarios::{adversarial_starts, reduced_deck_starts};

fn reduced_bank() -> u8 {
    20
}

#[test]
fn checker_rejects_broken_card_multiset() {
    let mut game = reduced_deck_starts(reduced_bank())[0];
    game.deck[Role::Duke.idx()] += 1;
    let err = check_state(&game).unwrap_err();
    assert_eq!(err.invariant, Invariant::CardMultiset);
}

#[test]
fn checker_rejects_coin_imbalance() {
    let mut game = reduced_deck_starts(reduced_bank())[0];
    game.treasury = game.treasury.saturating_sub(1);
    let err = check_state(&game).unwrap_err();
    assert_eq!(err.invariant, Invariant::CoinBounds);
}

#[test]
fn checker_rejects_deadlock() {
    let mut game = reduced_deck_starts(reduced_bank())[0];
    game.phase = Phase::AwaitBlock {
        action: coup_verify::model::Declared::untargeted(coup_verify::model::ActionKind::Tax),
        pending: 0,
    };
    let err = check_state(&game).unwrap_err();
    assert_eq!(err.invariant, Invariant::Deadlock);
}

#[test]
fn reduced_deck_exhaustive_model_check() {
    let starts = reduced_deck_starts(reduced_bank());
    let report = if cfg!(debug_assertions) {
        explore_bfs(
            &starts,
            ExploreConfig::bounded("reduced-deck-debug", 40_000, None),
        )
    } else {
        explore_bfs(
            &starts,
            ExploreConfig::exhaustive("reduced-deck-exhaustive"),
        )
    };
    println!("{}", report.summary_line());
    assert!(report.ok(), "invariant failures: {:?}", report.failures);
    if !cfg!(debug_assertions) {
        assert!(
            !report.truncated,
            "release search must exhaust the reduced graph"
        );
    }
    let min_states = if cfg!(debug_assertions) {
        25_000
    } else {
        100_000
    };
    assert!(
        report.unique_states >= min_states,
        "expected at least {min_states} unique states, explored {}",
        report.unique_states
    );
}

#[test]
fn adversarial_subgraphs_hold_invariants() {
    let mut total_states = 0usize;
    let mut total_transitions = 0usize;
    let started = std::time::Instant::now();
    for (label, start) in adversarial_starts() {
        check_state(&start).unwrap();
        let cap = if cfg!(debug_assertions) {
            8_000
        } else {
            80_000
        };
        let report = explore_bfs(&[start], ExploreConfig::bounded(label, cap, Some(12)));
        println!("{}", report.summary_line());
        assert!(report.ok(), "{label} failures: {:?}", report.failures);
        total_states += report.unique_states;
        total_transitions += report.transitions;
    }
    println!(
        "COUP_VERIFY label=adversarial-total unique_states={} transitions={} runtime_ms={}",
        total_states,
        total_transitions,
        started.elapsed().as_millis()
    );
}

#[test]
fn dfs_and_bfs_both_discharge_invariants() {
    let starts = reduced_deck_starts(reduced_bank());
    let bfs = explore_bfs(
        &starts[..1],
        ExploreConfig::bounded("bfs-small", 4_000, Some(5)),
    );
    let dfs = explore_dfs(
        &starts[..1],
        ExploreConfig {
            order: coup_verify::explore::SearchOrder::Dfs,
            max_states: Some(4_000),
            max_coins: Some(5),
            label: "dfs-small".into(),
        },
    );
    println!("{}", bfs.summary_line());
    println!("{}", dfs.summary_line());
    assert!(bfs.ok() && dfs.ok());
    assert!(bfs.unique_states >= 1_000 && dfs.unique_states >= 1_000);
}
