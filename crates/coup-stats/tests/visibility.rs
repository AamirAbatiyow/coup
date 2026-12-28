mod common;

use common::*;
use coup_stats::{
    analyze_game_live, analyze_game_post_game, analyze_live_json, parse_event_log,
    public_projection, ActionKind, GameEvent, Role,
};

#[test]
fn public_projection_strips_hidden_hands_and_draws() {
    let log = surviving_bluff_game();
    let public = public_projection(&log);
    assert!(public.iter().all(|event| !event.is_hidden()));
    assert!(!public
        .iter()
        .any(|event| matches!(event, GameEvent::CardsDealt { .. })));

    let json = serde_json::to_string(&public).unwrap();
    assert!(!json.contains("cards_dealt"));
    assert!(!json.contains("card_replaced"));
    assert!(!json.contains("exchange_completed"));
}

#[test]
fn live_report_json_never_contains_face_down_roles() {
    let log = vec![
        started(&[("alice", 2), ("bob", 2)]),
        dealt(&[
            ("alice", &[Role::Contessa, Role::Ambassador]),
            ("bob", &[Role::Assassin, Role::Captain]),
        ]),
        action("alice", ActionKind::Income, None),
        coins("alice", 3),
    ];

    let live = analyze_game_live(&log).unwrap();
    let json = serde_json::to_string(&live).unwrap();
    for hidden in ["contessa", "ambassador", "assassin", "captain", "duke"] {
        let quoted = format!("\"{hidden}\"");
        assert!(
            !json.to_lowercase().contains(&quoted),
            "live report leaked hidden role {hidden}: {json}"
        );
    }
}

#[test]
fn post_game_analysis_before_game_over_does_not_return_bluff_truth() {
    let mut log = surviving_bluff_game();
    log.pop();
    assert_eq!(
        analyze_game_post_game(&log).unwrap_err(),
        coup_stats::StatsError::GameNotOver
    );

    let live = analyze_game_live(&log).unwrap();
    let json = serde_json::to_value(&live).unwrap();
    assert!(json.get("awards").is_none());
    assert!(json["players"][0].get("bluff").is_none());
}

#[test]
fn json_boundary_parses_a_public_log() {
    let log = public_projection(&caught_bluff_then_comeback());
    let json = serde_json::to_string(&log).unwrap();
    let parsed = parse_event_log(&json).unwrap();
    assert_eq!(parsed, log);
    let live = analyze_live_json(&json).unwrap();
    assert!(live.game_over);
}

#[test]
fn hidden_roles_stay_out_of_live_analysis_even_when_the_authoritative_log_is_supplied() {
    let log = surviving_bluff_game();
    let live = analyze_game_live(&log).unwrap();
    let encoded = serde_json::to_string(&live).unwrap();
    assert!(!encoded.contains("bluff"));
    let post = analyze_game_post_game(&log).unwrap();
    assert!(post.players.iter().any(|player| player.bluff.bluffs > 0));
}
