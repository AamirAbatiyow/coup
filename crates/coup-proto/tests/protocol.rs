use coup_proto::codec::{decode_frame, encode_json_text, encode_payload};
use coup_proto::delta::hidden_cards_are_opaque;
use coup_proto::model::{Codec, EventView, Payload, PlayerId, Seq, SnapshotBody, TableView};
use coup_proto::sync::{ClientSync, Ingest, Outbox, Recover};
use coup_proto::trace::generate_transitions;
use coup_proto::ProtoError;

fn play_stream(codec: Codec, transitions: &[coup_proto::trace::Transition], viewer: usize) {
    let mut outbox = Outbox::new(codec, PlayerId(viewer as u8), 64);
    let mut client = ClientSync::new();
    for (i, step) in transitions.iter().enumerate() {
        let frame = outbox
            .push(step.views[viewer].clone(), step.events.clone())
            .unwrap();
        let ingest = client.ingest(&frame).unwrap();
        match ingest {
            Ingest::Snapshot { seq } | Ingest::Applied { seq } => {
                assert_eq!(seq, Seq((i as u32) + 1));
            }
            other => panic!("unexpected ingest {other:?} at {i}"),
        }
        assert_eq!(client.view.as_ref().unwrap(), &step.views[viewer]);
        assert!(hidden_cards_are_opaque(client.view.as_ref().unwrap()));
    }
}

#[test]
fn postcard_and_json_streams_reconstruct_views() {
    let transitions = generate_transitions(7, 4, 250);
    play_stream(Codec::Postcard, &transitions, 0);
    play_stream(Codec::Json, &transitions, 1);
}

#[test]
fn json_text_fallback_roundtrip_matches_binary_json() {
    let transitions = generate_transitions(3, 3, 20);
    let view = transitions[0].views[0].clone();
    let payload = Payload::Snapshot(SnapshotBody {
        view,
        events: transitions[0].events.clone(),
    });
    let binary = encode_payload(Codec::Json, Seq(1), &payload).unwrap();
    let (_, decoded) = decode_frame(&binary).unwrap();
    let text = encode_json_text(Seq(1), &payload).unwrap();
    let (seq, from_text) = coup_proto::decode_json_text(&text).unwrap();
    assert_eq!(seq, Seq(1));
    assert_eq!(decoded, from_text);
}

#[test]
fn hidden_roles_never_appear_in_opponent_json() {
    let transitions = generate_transitions(11, 4, 80);
    for step in &transitions {
        let viewer = &step.views[0];
        let json = serde_json::to_string(viewer).unwrap();
        for player in viewer.players.iter().skip(1) {
            for card in &player.influences {
                assert!(card.is_hidden());
            }
        }
        // Own roles may appear. Opponent hidden slots serialize as "hidden"
        // and must not include a known role object for those seats.
        assert!(json.contains("\"hidden\"") || viewer.players[1].influences.is_empty());
        assert!(hidden_cards_are_opaque(viewer));
        let opponent = &step.views[1];
        assert!(opponent.players[0]
            .influences
            .iter()
            .all(|card| card.is_hidden() || opponent.players[0].eliminated));
    }
}

#[test]
fn gap_is_reported_and_duplicate_is_ignored() {
    let transitions = generate_transitions(5, 2, 6);
    let mut outbox = Outbox::new(Codec::Postcard, PlayerId(0), 16);
    let mut frames = Vec::new();
    for step in &transitions {
        frames.push(
            outbox
                .push(step.views[0].clone(), step.events.clone())
                .unwrap(),
        );
    }
    let mut client = ClientSync::new();
    client.ingest(&frames[0]).unwrap();
    client.ingest(&frames[1]).unwrap();
    let dup = client.ingest(&frames[1]).unwrap();
    assert_eq!(dup, Ingest::Duplicate { seq: Seq(2) });
    let gap = client.ingest(&frames[3]).unwrap();
    assert_eq!(
        gap,
        Ingest::Gap {
            expected: Seq(3),
            got: Seq(4)
        }
    );
    assert_eq!(client.last_seq, Seq(2));
}

#[test]
fn reconnect_replays_missed_deltas_inside_history() {
    let transitions = generate_transitions(9, 4, 40);
    let mut outbox = Outbox::new(Codec::Postcard, PlayerId(0), 32);
    let mut frames = Vec::new();
    for step in &transitions {
        frames.push(
            outbox
                .push(step.views[0].clone(), step.events.clone())
                .unwrap(),
        );
    }
    let mut client = ClientSync::new();
    for frame in frames.iter().take(10) {
        client.ingest(frame).unwrap();
    }
    assert_eq!(client.last_seq, Seq(10));
    match outbox.recover(Seq(10)) {
        Recover::Replay(replay) => {
            assert_eq!(replay.len(), 30);
            for frame in replay {
                client.ingest(&frame).unwrap();
            }
        }
        other => panic!("expected replay, got {other:?}"),
    }
    assert_eq!(client.view.as_ref().unwrap(), &transitions[39].views[0]);
    assert_eq!(outbox.recover(Seq(40)), Recover::CaughtUp);
}

#[test]
fn reconnect_falls_back_to_snapshot_when_history_expires() {
    let transitions = generate_transitions(2, 3, 20);
    let mut outbox = Outbox::new(Codec::Postcard, PlayerId(0), 4);
    for step in &transitions {
        outbox
            .push(step.views[0].clone(), step.events.clone())
            .unwrap();
    }
    assert_eq!(outbox.recover(Seq(2)), Recover::NeedSnapshot);
    let snap = outbox
        .snapshot_frame(vec![EventView::GameStarted { players: 3 }])
        .unwrap();
    let mut client = ClientSync::new();
    client.ingest(&snap).unwrap();
    assert_eq!(client.view.as_ref().unwrap(), &transitions[19].views[0]);
}

#[test]
fn ten_thousand_transitions_stay_in_sync_for_every_seat() {
    let transitions = generate_transitions(1, 4, 10_000);
    assert_eq!(transitions.len(), 10_000);
    for viewer in 0..4 {
        play_stream(Codec::Postcard, &transitions, viewer);
    }
}

#[test]
fn rejects_unknown_player_patch() {
    let transitions = generate_transitions(1, 2, 2);
    let mut view: TableView = transitions[0].views[0].clone();
    let err = coup_proto::apply_patches(
        &mut view,
        &[coup_proto::Patch::PlayerCoins {
            player: PlayerId(5),
            coins: 9,
        }],
    )
    .unwrap_err();
    assert_eq!(err, ProtoError::UnknownPlayer(5));
}
