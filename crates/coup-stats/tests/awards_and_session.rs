mod common;

use common::*;
use coup_stats::{
    analyze_game_post_game, analyze_session_live, analyze_session_post_game, AwardKind, RoomId,
    RoomSession,
};

#[test]
fn awards_name_the_bluffer_detector_tax_collector_and_executioner() {
    let report = analyze_game_post_game(&surviving_bluff_game()).unwrap();

    let master = report
        .awards
        .iter()
        .find(|award| award.kind == AwardKind::MasterBluffer)
        .expect("alice survived two bluffs");
    assert_eq!(master.title, "Master Bluffer");
    assert_eq!(master.winners, vec![pid("alice")]);
    assert_eq!(master.score, 2);

    let tax = report
        .awards
        .iter()
        .find(|award| award.kind == AwardKind::TaxCollector)
        .expect("alice resolved a tax");
    assert_eq!(tax.winners, vec![pid("alice")]);

    let cold = report
        .awards
        .iter()
        .find(|award| award.kind == AwardKind::ColdBlooded)
        .expect("influence was removed by coup or assassinate");
    assert!(cold.score >= 1);
    assert_eq!(cold.title, "Cold-Blooded");
}

#[test]
fn human_lie_detector_goes_to_the_successful_challenger() {
    let report = analyze_game_post_game(&caught_bluff_then_comeback()).unwrap();
    let detector = report
        .awards
        .iter()
        .find(|award| award.kind == AwardKind::HumanLieDetector)
        .unwrap();
    assert_eq!(detector.title, "Human Lie Detector");
    assert_eq!(detector.winners, vec![pid("bob")]);
    assert_eq!(detector.score, 1);
}

#[test]
fn biggest_comeback_tracks_the_winner_after_a_standing_deficit() {
    let report = analyze_game_post_game(&surviving_bluff_game()).unwrap();
    assert_eq!(report.winner.as_str(), "alice");
    assert_eq!(report.biggest_comeback.player.as_str(), "alice");
    assert!(
        report.biggest_comeback.deficit > 0,
        "alice fell behind before winning, deficit={}",
        report.biggest_comeback.deficit
    );
}

#[test]
fn room_session_aggregates_two_finished_games() {
    let session = RoomSession {
        room_id: RoomId::from("room-1"),
        games: vec![surviving_bluff_game(), caught_bluff_then_comeback()],
    };

    let live = analyze_session_live(&session).unwrap();
    assert_eq!(live.games.len(), 2);
    let alice_live = live
        .players
        .iter()
        .find(|player| player.player.as_str() == "alice")
        .unwrap();
    assert_eq!(alice_live.games_played, 2);
    assert_eq!(alice_live.wins, 1);

    let post = analyze_session_post_game(&session).unwrap();
    let alice = post
        .players
        .iter()
        .find(|player| player.player.as_str() == "alice")
        .unwrap();
    assert_eq!(alice.games_played, 2);
    assert_eq!(alice.wins, 1);
    assert_eq!(alice.bluffs, 3); // 2 surviving + 1 caught
    assert!(alice.bluff_frequency > 0.0);
    assert!(post
        .awards
        .iter()
        .any(|award| award.kind == AwardKind::MasterBluffer));
    assert!(post.biggest_comeback.deficit >= 0);
}

#[test]
fn unfinished_session_cannot_unlock_post_game_awards() {
    let mut unfinished = surviving_bluff_game();
    unfinished.pop();
    let session = RoomSession {
        room_id: RoomId::from("room-1"),
        games: vec![unfinished],
    };
    assert!(analyze_session_live(&session).is_ok());
    assert_eq!(
        analyze_session_post_game(&session).unwrap_err(),
        coup_stats::StatsError::GameNotOver
    );
}
