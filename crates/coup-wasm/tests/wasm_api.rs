use coup_wasm::{
    create_game_json, format_action_summary_json, legal_actions_json, project_state_json,
    replay_game_json, replay_step_json, validate_move_json,
};
use serde_json::{json, Value};

fn created() -> String {
    create_game_json(
        &json!({
            "playerIds": ["a", "b", "c"],
            "seed": 42
        })
        .to_string(),
    )
    .expect("create")
}

#[test]
fn legal_actions_lists_opening_moves_for_current_player() {
    let state = created();
    let actions: Value = serde_json::from_str(&legal_actions_json(&state, "a").unwrap()).unwrap();
    let kinds: Vec<&str> = actions
        .as_array()
        .unwrap()
        .iter()
        .map(|command| command["kind"].as_str().unwrap())
        .collect();
    assert!(kinds.contains(&"income"));
    assert!(kinds.contains(&"foreignAid"));
    assert!(kinds.contains(&"tax"));
    assert!(kinds.contains(&"exchange"));
    assert!(kinds.contains(&"steal"));
    assert!(!kinds.contains(&"coup"));
}

#[test]
fn validate_move_accepts_legal_and_rejects_illegal() {
    let state = created();
    let ok: Value = serde_json::from_str(
        &validate_move_json(&state, "a", &json!({"kind":"income"}).to_string()).unwrap(),
    )
    .unwrap();
    assert_eq!(ok["ok"], true);

    let bad: Value = serde_json::from_str(
        &validate_move_json(&state, "b", &json!({"kind":"income"}).to_string()).unwrap(),
    )
    .unwrap();
    assert_eq!(bad["ok"], false);
    assert_eq!(bad["error"]["code"], "illegalMove");
}

#[test]
fn format_action_summary_names_the_command() {
    assert_eq!(
        format_action_summary_json(&json!({"kind":"income"}).to_string()).unwrap(),
        "Income"
    );
    assert_eq!(
        format_action_summary_json(&json!({"kind":"assassinate","target":"b"}).to_string())
            .unwrap(),
        "Assassinate b (Assassin)"
    );
}

#[test]
fn replay_step_matches_full_log_replay() {
    let start = created();
    let after_income =
        replay_step_json(&start, "a", &json!({"kind":"income"}).to_string()).unwrap();
    let log = json!({
        "playerIds": ["a", "b", "c"],
        "seed": 42,
        "steps": [{"playerId": "a", "command": {"kind": "income"}}]
    });
    let replayed = replay_game_json(&log.to_string()).unwrap();
    assert_eq!(after_income, replayed);
}

#[test]
fn same_seed_and_log_replay_is_deterministic() {
    let log = json!({
        "playerIds": ["a", "b"],
        "seed": 99,
        "steps": [
            {"playerId": "a", "command": {"kind": "income"}},
            {"playerId": "b", "command": {"kind": "foreignAid"}},
            {"playerId": "a", "command": {"kind": "pass"}}
        ]
    });
    let first = replay_game_json(&log.to_string()).unwrap();
    let second = replay_game_json(&log.to_string()).unwrap();
    assert_eq!(first, second);
}

#[test]
fn projected_view_supports_client_legal_actions_without_hidden_cards() {
    let state = created();
    let view = project_state_json(&state, "a").unwrap();
    let parsed: Value = serde_json::from_str(&view).unwrap();
    let encoded = parsed.to_string();
    assert!(!encoded.contains("\"deck\":"));
    let from_full: Value = serde_json::from_str(&legal_actions_json(&state, "a").unwrap()).unwrap();
    let from_view: Value = serde_json::from_str(&legal_actions_json(&view, "a").unwrap()).unwrap();
    assert_eq!(from_full, from_view);

    let opponent_view = project_state_json(&state, "b").unwrap();
    let opponent_actions: Value =
        serde_json::from_str(&legal_actions_json(&opponent_view, "b").unwrap()).unwrap();
    assert_eq!(opponent_actions, json!([]));
}

#[test]
fn projected_json_omits_hidden_card_ids() {
    let state = created();
    let full: Value = serde_json::from_str(&state).unwrap();
    let view = project_state_json(&state, "a").unwrap();
    for player in full["players"].as_array().unwrap() {
        if player["id"] == "a" {
            continue;
        }
        for card in player["influences"].as_array().unwrap() {
            let id = card["id"].as_str().unwrap();
            let quoted = format!("\"{id}\"");
            assert!(
                !view.contains(&quoted),
                "projected view leaked hidden card {id}"
            );
        }
    }
    for card in full["deck"].as_array().unwrap() {
        let id = card["id"].as_str().unwrap();
        let quoted = format!("\"{id}\"");
        assert!(
            !view.contains(&quoted),
            "projected view leaked deck card {id}"
        );
    }
}
