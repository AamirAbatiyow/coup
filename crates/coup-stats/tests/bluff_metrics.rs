mod common;

use common::*;
use coup_stats::{
    analyze_game_live, analyze_game_post_game, ActionKind, InfluenceLossReason, Role, StatsError,
};

#[test]
fn unchallenged_false_tax_is_a_surviving_bluff_after_game_over() {
    let log = surviving_bluff_game();
    let report = analyze_game_post_game(&log).expect("finished authoritative log");
    let alice = report
        .players
        .iter()
        .find(|player| player.live.player.as_str() == "alice")
        .unwrap();

    assert_eq!(alice.bluff.claims, 2);
    assert_eq!(alice.bluff.bluffs, 2);
    assert_eq!(alice.bluff.surviving_bluffs, 2);
    assert_eq!(alice.bluff.caught_bluffs, 0);
    assert!((alice.bluff.bluff_frequency - 1.0).abs() < f64::EPSILON);
    assert!((alice.bluff.bluff_survival_rate - 1.0).abs() < f64::EPSILON);
}

#[test]
fn challenged_bluff_is_caught_and_does_not_survive() {
    let log = caught_bluff_then_comeback();
    let report = analyze_game_post_game(&log).unwrap();
    let alice = report
        .players
        .iter()
        .find(|player| player.live.player.as_str() == "alice")
        .unwrap();
    let bob = report
        .players
        .iter()
        .find(|player| player.live.player.as_str() == "bob")
        .unwrap();

    assert_eq!(alice.bluff.bluffs, 1);
    assert_eq!(alice.bluff.surviving_bluffs, 0);
    assert_eq!(alice.bluff.caught_bluffs, 1);
    assert!((alice.bluff.bluff_survival_rate - 0.0).abs() < f64::EPSILON);
    assert_eq!(bob.live.successful_challenges, 1);
    assert_eq!(bob.live.failed_challenges, 0);
}

#[test]
fn true_claim_is_not_a_bluff_and_failed_challenge_is_counted() {
    let log = vec![
        started(&[("alice", 2), ("bob", 2)]),
        dealt(&[
            ("alice", &[Role::Duke, Role::Captain]),
            ("bob", &[Role::Contessa, Role::Ambassador]),
        ]),
        action("alice", ActionKind::Tax, None),
        challenge("bob", "alice", Role::Duke),
        proved("alice", Role::Duke, "bob"),
        reveal(
            "bob",
            Role::Contessa,
            InfluenceLossReason::LostChallenge,
            Some("alice"),
        ),
        replaced("alice", Role::Assassin),
        coins("alice", 5),
        action("bob", ActionKind::Income, None),
        coins("bob", 3),
        action("alice", ActionKind::Coup, Some("bob")),
        coins("alice", 0),
        reveal(
            "bob",
            Role::Ambassador,
            InfluenceLossReason::Coup,
            Some("alice"),
        ),
        eliminated("bob"),
        game_over("alice"),
    ];

    let report = analyze_game_post_game(&log).unwrap();
    let alice = &report.players[0];
    let bob = &report.players[1];
    assert_eq!(alice.bluff.claims, 1);
    assert_eq!(alice.bluff.bluffs, 0);
    assert_eq!(alice.bluff.bluff_frequency, 0.0);
    assert_eq!(bob.live.failed_challenges, 1);
    assert_eq!(bob.live.successful_challenges, 0);
}

#[test]
fn conceding_a_true_claim_is_a_successful_challenge_but_not_a_bluff() {
    let log = vec![
        started(&[("alice", 2), ("bob", 2)]),
        dealt(&[
            ("alice", &[Role::Duke, Role::Captain]),
            ("bob", &[Role::Contessa, Role::Ambassador]),
        ]),
        action("alice", ActionKind::Tax, None),
        challenge("bob", "alice", Role::Duke),
        conceded("alice", Role::Duke, "bob"),
        reveal(
            "alice",
            Role::Captain,
            InfluenceLossReason::FailedChallenge,
            Some("bob"),
        ),
        action("bob", ActionKind::Coup, Some("alice")),
        coins("bob", 0),
        reveal("alice", Role::Duke, InfluenceLossReason::Coup, Some("bob")),
        eliminated("alice"),
        game_over("bob"),
    ];

    let report = analyze_game_post_game(&log).unwrap();
    let alice = &report.players[0];
    let bob = &report.players[1];
    assert_eq!(alice.bluff.claims, 1);
    assert_eq!(alice.bluff.bluffs, 0);
    assert_eq!(bob.live.successful_challenges, 1);
}

#[test]
fn exchange_updates_the_authoritative_hand_before_later_claims() {
    let log = vec![
        started(&[("alice", 2), ("bob", 2)]),
        dealt(&[
            ("alice", &[Role::Ambassador, Role::Contessa]),
            ("bob", &[Role::Duke, Role::Captain]),
        ]),
        action("alice", ActionKind::Exchange, None),
        unchallenged("alice", Role::Ambassador),
        exchanged("alice", &[Role::Assassin, Role::Contessa]),
        action("bob", ActionKind::Income, None),
        coins("bob", 3),
        action("alice", ActionKind::Assassinate, Some("bob")),
        coins("alice", 0),
        unchallenged("alice", Role::Assassin),
        reveal(
            "bob",
            Role::Captain,
            InfluenceLossReason::Assassinate,
            Some("alice"),
        ),
        action("bob", ActionKind::Income, None),
        coins("bob", 4),
        action("alice", ActionKind::Coup, Some("bob")),
        coins("alice", 0),
        reveal("bob", Role::Duke, InfluenceLossReason::Coup, Some("alice")),
        eliminated("bob"),
        game_over("alice"),
    ];

    let report = analyze_game_post_game(&log).unwrap();
    let alice = &report.players[0];
    assert_eq!(alice.bluff.claims, 2);
    assert_eq!(alice.bluff.bluffs, 0);
}

#[test]
fn block_bluff_counts_toward_frequency_and_can_be_caught() {
    let log = vec![
        started(&[("alice", 2), ("bob", 2)]),
        dealt(&[
            ("alice", &[Role::Contessa, Role::Ambassador]),
            ("bob", &[Role::Captain, Role::Assassin]),
        ]),
        action("alice", ActionKind::ForeignAid, None),
        block("bob", Role::Duke),
        challenge("alice", "bob", Role::Duke),
        conceded("bob", Role::Duke, "alice"),
        reveal(
            "bob",
            Role::Assassin,
            InfluenceLossReason::FailedChallenge,
            Some("alice"),
        ),
        coins("alice", 4),
        action("bob", ActionKind::Income, None),
        coins("bob", 3),
        action("alice", ActionKind::Coup, Some("bob")),
        coins("alice", 0),
        reveal(
            "bob",
            Role::Captain,
            InfluenceLossReason::Coup,
            Some("alice"),
        ),
        eliminated("bob"),
        game_over("alice"),
    ];

    let report = analyze_game_post_game(&log).unwrap();
    let bob = report
        .players
        .iter()
        .find(|player| player.live.player.as_str() == "bob")
        .unwrap();
    let alice = report
        .players
        .iter()
        .find(|player| player.live.player.as_str() == "alice")
        .unwrap();
    assert_eq!(bob.bluff.claims, 1);
    assert_eq!(bob.bluff.bluffs, 1);
    assert_eq!(bob.bluff.caught_bluffs, 1);
    assert_eq!(alice.live.successful_challenges, 1);
}

#[test]
fn live_analysis_counts_public_challenges_without_bluff_truth() {
    let log = caught_bluff_then_comeback();
    let live_prefix = &log[..5];
    let report = analyze_game_live(live_prefix).unwrap();
    assert!(!report.game_over);
    let bob = report
        .players
        .iter()
        .find(|player| player.player.as_str() == "bob")
        .unwrap();
    assert_eq!(bob.successful_challenges, 1);

    let json = serde_json::to_string(&report).unwrap();
    assert!(!json.contains("bluff_frequency"));
    assert!(!json.contains("bluff_survival"));
    assert!(!json.contains("surviving_bluffs"));
}

#[test]
fn post_game_metrics_are_rejected_before_game_over() {
    let log = surviving_bluff_game();
    let mid_game = &log[..log.len() - 1];
    let err = analyze_game_post_game(mid_game).unwrap_err();
    assert_eq!(err, StatsError::GameNotOver);
}

#[test]
fn post_game_metrics_require_the_authoritative_deal() {
    let log = surviving_bluff_game();
    let public = coup_stats::public_projection(&log);
    let err = analyze_game_post_game(&public).unwrap_err();
    assert_eq!(err, StatsError::IncompleteAuthoritativeLog("cards_dealt"));
}
