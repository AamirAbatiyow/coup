mod common;

use common::*;
use coup_stats::{analyze_game_live, parse_event_log, ActionKind, StatsError};

#[test]
fn rejects_logs_that_do_not_start_with_game_started() {
    let err = analyze_game_live(&[action("alice", ActionKind::Income, None)]).unwrap_err();
    match err {
        StatsError::InvalidLog(reason) => {
            assert!(reason.contains("game_started"));
        }
        other => panic!("unexpected error {other:?}"),
    }
}

#[test]
fn rejects_unknown_players_at_the_boundary() {
    let log = vec![
        started(&[("alice", 2), ("bob", 2)]),
        action("cara", ActionKind::Income, None),
    ];
    let err = analyze_game_live(&log).unwrap_err();
    match err {
        StatsError::InvalidLog(reason) => assert!(reason.contains("unknown player")),
        other => panic!("unexpected error {other:?}"),
    }
}

#[test]
fn rejects_invalid_json() {
    let err = parse_event_log("{not json").unwrap_err();
    match err {
        StatsError::InvalidJson(_) => {}
        other => panic!("unexpected error {other:?}"),
    }
}

#[test]
fn rejects_proved_claim_without_a_challenge() {
    let log = vec![
        started(&[("alice", 2), ("bob", 2)]),
        action("alice", ActionKind::Tax, None),
        proved("alice", coup_stats::Role::Duke, "bob"),
    ];
    let err = analyze_game_live(&log).unwrap_err();
    match err {
        StatsError::InvalidLog(reason) => {
            assert!(reason.contains("without a challenge"));
        }
        other => panic!("unexpected error {other:?}"),
    }
}

#[test]
fn rejects_claim_resolution_without_an_open_claim() {
    let log = vec![
        started(&[("alice", 2), ("bob", 2)]),
        unchallenged("alice", coup_stats::Role::Duke),
    ];
    let err = analyze_game_live(&log).unwrap_err();
    match err {
        StatsError::InvalidLog(_) => {}
        other => panic!("unexpected error {other:?}"),
    }
}
