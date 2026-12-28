use coup_stateright::config::{Config, Guards};
use coup_stateright::{build_model, RoomModel, ALWAYS_PROPERTIES, SOMETIMES_PROPERTIES};
use stateright::{Checker, Model};

fn threads() -> usize {
    1
}

fn assert_always<C>(checker: &C)
where
    C: Checker<RoomModel>,
{
    for name in ALWAYS_PROPERTIES {
        checker.assert_no_discovery(name);
    }
}

fn assert_sometimes<C>(checker: &C, names: &[&'static str])
where
    C: Checker<RoomModel>,
{
    for name in names {
        checker.assert_any_discovery(name);
    }
}

fn report<C>(label: &str, checker: &C)
where
    C: Checker<RoomModel>,
{
    eprintln!(
        "{label} unique_states={} generated={} depth={}",
        checker.unique_state_count(),
        checker.state_count(),
        checker.max_depth()
    );
}

#[test]
fn session_actor_bfs_holds_and_reaches() {
    let checker = build_model(Config::session())
        .checker()
        .threads(threads())
        .spawn_bfs()
        .join();
    report("session BFS", &checker);
    assert_always(&checker);
    assert_sometimes(
        &checker,
        &["reconnect_succeeds_mid_game", "host_failover_succeeds"],
    );
}

#[test]
fn session_actor_dfs_holds_and_reaches() {
    let checker = build_model(Config::session())
        .checker()
        .threads(threads())
        .spawn_dfs()
        .join();
    report("session DFS", &checker);
    assert_always(&checker);
    assert_sometimes(
        &checker,
        &["reconnect_succeeds_mid_game", "host_failover_succeeds"],
    );
}

#[test]
fn match_actor_bfs_holds_and_reaches() {
    let checker = build_model(Config::exhaustive())
        .checker()
        .threads(threads())
        .spawn_bfs()
        .join();
    report("match BFS", &checker);
    checker.assert_properties();
    assert_always(&checker);
    assert_sometimes(&checker, &SOMETIMES_PROPERTIES);
}

#[test]
fn match_actor_dfs_holds_and_reaches() {
    let checker = build_model(Config::exhaustive())
        .checker()
        .threads(threads())
        .spawn_dfs()
        .join();
    report("match DFS", &checker);
    checker.assert_properties();
    assert_always(&checker);
    assert_sometimes(&checker, &SOMETIMES_PROPERTIES);
}

#[test]
fn block_lossy_reorder_and_duplicating_probes_hold() {
    for (label, cfg) in [
        ("block", Config::block_match()),
        ("lossy", Config::lossy_probe()),
        ("reorder", Config::reordering_probe()),
        ("duplicating", Config::duplicating_probe()),
    ] {
        let checker = build_model(cfg)
            .checker()
            .threads(threads())
            .spawn_bfs()
            .join();
        report(label, &checker);
        assert_always(&checker);
    }
}

#[test]
fn production_mutation_baseline_has_zero_violations() {
    let checker = build_model(Config::mutation())
        .checker()
        .threads(threads())
        .spawn_bfs()
        .join();
    report("mutation baseline BFS", &checker);
    assert_always(&checker);
}

#[test]
fn mutation_without_dedup_finds_counterexample() {
    let checker = build_model(Config::mutation().with_guards(Guards::without_dedup()))
        .checker()
        .threads(threads())
        .spawn_bfs()
        .join();
    let path = checker.assert_any_discovery("idempotent_command_processing");
    let actions = path.into_actions();
    assert!(
        !actions.is_empty(),
        "expected a concrete counterexample path"
    );
    eprintln!(
        "dedup mutation counterexample length={} unique_states={}",
        actions.len(),
        checker.unique_state_count()
    );
    for action in &actions {
        eprintln!("  {action:?}");
    }

    let real = build_model(Config::mutation())
        .checker()
        .threads(threads())
        .spawn_bfs()
        .join();
    real.assert_no_discovery("idempotent_command_processing");
}

#[test]
fn mutation_without_single_resolution_finds_counterexample() {
    let checker = build_model(Config::mutation().with_guards(Guards::without_single_resolution()))
        .checker()
        .threads(threads())
        .spawn_bfs()
        .join();
    let path = checker.assert_any_discovery("no_double_challenge_resolution");
    let actions = path.into_actions();
    assert!(
        !actions.is_empty(),
        "expected a concrete counterexample path"
    );
    eprintln!(
        "resolution mutation counterexample length={} unique_states={}",
        actions.len(),
        checker.unique_state_count()
    );
    for action in &actions {
        eprintln!("  {action:?}");
    }

    let real = build_model(Config::mutation())
        .checker()
        .threads(threads())
        .spawn_bfs()
        .join();
    real.assert_no_discovery("no_double_challenge_resolution");
}
