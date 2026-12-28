use coup_tui::engine::{Command, Role};
use coup_tui::protocol::{
    encode_client, parse_client_message, parse_server_message, ClientMessage, SeatRole,
    ServerMessage,
};

#[test]
fn hello_and_command_round_trip_on_the_wire() {
    let hello = ClientMessage::Hello {
        session_token: "a".repeat(48),
    };
    let parsed = parse_client_message(&encode_client(&hello)).unwrap();
    assert_eq!(parsed, hello);

    let command = ClientMessage::Command {
        command_id: "cmd-123456".into(),
        command: Command::Steal {
            target: "pl_bbbb".into(),
        },
    };
    let raw = encode_client(&command);
    assert!(raw.contains("\"kind\":\"steal\""));
    assert!(raw.contains("\"commandId\""));
    assert_eq!(parse_client_message(&raw).unwrap(), command);
}

#[test]
fn snapshot_messages_parse_from_browser_server_shape() {
    let raw = r#"{
        "type":"snapshot",
        "snapshot":{
            "roomCode":"ABCD",
            "joinPath":"/r/ABCD",
            "hostId":"pl_aaaa",
            "started":true,
            "phaseKind":"awaitAction",
            "phaseLabel":"Aamir to act",
            "you":{"id":"pl_aaaa","role":"player","cards":[{"id":"c1","role":"duke"}],"exchangeDrawn":null},
            "players":[{"id":"pl_aaaa","name":"Aamir","coins":2,"influenceCount":1,"revealed":[],"alive":true,"connected":true,"host":true,"bot":false}],
            "actorId":"pl_aaaa",
            "waitingOn":["pl_aaaa"],
            "influenceLossPlayerId":null,
            "exchangePlayerId":null,
            "proveClaimantId":null,
            "winnerId":null,
            "treasury":40,
            "turn":1,
            "log":["The coup begins."],
            "legal":[{"kind":"income"}]
        }
    }"#;
    match parse_server_message(raw).unwrap() {
        ServerMessage::Snapshot { snapshot } => {
            assert_eq!(snapshot.room_code, "ABCD");
            assert_eq!(snapshot.you.unwrap().role, SeatRole::Player);
            assert_eq!(snapshot.legal, vec![Command::Income]);
        }
        other => panic!("expected snapshot, got {other:?}"),
    }
}

#[test]
fn block_command_uses_camel_case_roles() {
    let command = Command::Block {
        role: Role::Contessa,
    };
    let raw = serde_json::to_string(&command).unwrap();
    assert_eq!(raw, r#"{"kind":"block","role":"contessa"}"#);
}
