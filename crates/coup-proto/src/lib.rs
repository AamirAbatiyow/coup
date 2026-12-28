//! Versioned Coup WebSocket protocol with compact binary frames, a JSON
//! fallback, player-scoped delta patches, and sequence-based reconnect.

#![deny(unsafe_code)]

pub mod codec;
pub mod delta;
pub mod error;
pub mod frame;
pub mod model;
pub mod sync;
pub mod trace;

pub use codec::{decode_frame, decode_json_text, encode_json_text, encode_payload};
pub use delta::{apply_patches, diff_views, hidden_cards_are_opaque};
pub use error::ProtoError;
pub use frame::{encode_frame, FrameRef, PROTOCOL_VERSION};
pub use model::*;
pub use sync::{ClientSync, Ingest, Outbox, Recover};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::{decode_payload, encode_value};
    use crate::model::{Codec, FrameKind, Payload, Seq, SnapshotBody};

    fn sample_view(viewer: u8) -> TableView {
        TableView {
            viewer: PlayerId(viewer),
            players: vec![
                PlayerView {
                    id: PlayerId(0),
                    coins: 2,
                    influences: if viewer == 0 {
                        vec![
                            VisibleCard::Known {
                                id: CardId(0),
                                role: Role::Duke,
                            },
                            VisibleCard::Known {
                                id: CardId(1),
                                role: Role::Captain,
                            },
                        ]
                    } else {
                        vec![VisibleCard::Hidden, VisibleCard::Hidden]
                    },
                    revealed: vec![],
                    eliminated: false,
                },
                PlayerView {
                    id: PlayerId(1),
                    coins: 2,
                    influences: if viewer == 1 {
                        vec![
                            VisibleCard::Known {
                                id: CardId(2),
                                role: Role::Assassin,
                            },
                            VisibleCard::Known {
                                id: CardId(3),
                                role: Role::Contessa,
                            },
                        ]
                    } else {
                        vec![VisibleCard::Hidden, VisibleCard::Hidden]
                    },
                    revealed: vec![],
                    eliminated: false,
                },
            ],
            deck_count: 11,
            treasury: 0,
            bank: 46,
            phase: PhaseView::AwaitAction { actor: PlayerId(0) },
            actor: PlayerId(0),
            turn: 1,
        }
    }

    #[test]
    fn header_parse_borrows_payload_bytes() {
        let payload = b"abc";
        let buf = encode_frame(Codec::Postcard, FrameKind::Ack, Seq(7), payload).unwrap();
        let frame = FrameRef::parse(&buf).unwrap();
        assert_eq!(frame.seq, Seq(7));
        assert_eq!(frame.payload, payload);
        assert!(frame.payload_is_borrowed_from(&buf));
        assert_eq!(
            frame.payload.as_ptr(),
            buf[crate::error::HEADER_LEN..].as_ptr()
        );
    }

    #[test]
    fn rejects_bad_magic_version_and_truncation() {
        let mut buf = encode_frame(Codec::Json, FrameKind::Hello, Seq(1), b"{}").unwrap();
        buf[0] = b'X';
        assert_eq!(FrameRef::parse(&buf).unwrap_err(), ProtoError::BadMagic);

        let mut buf = encode_frame(Codec::Json, FrameKind::Hello, Seq(1), b"{}").unwrap();
        buf[2] = 9;
        assert_eq!(
            FrameRef::parse(&buf).unwrap_err(),
            ProtoError::UnsupportedVersion(9)
        );

        let buf = encode_frame(Codec::Json, FrameKind::Hello, Seq(1), b"{}").unwrap();
        assert_eq!(
            FrameRef::parse(&buf[..10]).unwrap_err(),
            ProtoError::TruncatedHeader
        );
        assert!(matches!(
            FrameRef::parse(&buf[..buf.len() - 1]).unwrap_err(),
            ProtoError::TruncatedPayload { .. }
        ));
    }

    #[test]
    fn postcard_and_json_roundtrip_snapshot() {
        let view = sample_view(0);
        let payload = Payload::Snapshot(SnapshotBody {
            view: view.clone(),
            events: vec![EventView::GameStarted { players: 2 }],
        });
        for codec in [Codec::Json, Codec::Postcard] {
            let frame = encode_payload(codec, Seq(1), &payload).unwrap();
            let (parsed, decoded) = decode_frame(&frame).unwrap();
            assert_eq!(parsed.codec, codec);
            assert_eq!(decoded, payload);
        }
        let text = encode_json_text(Seq(1), &payload).unwrap();
        let (seq, decoded) = decode_json_text(&text).unwrap();
        assert_eq!(seq, Seq(1));
        assert_eq!(decoded, payload);
        let _ = encode_value(Codec::Postcard, &view).unwrap();
        let _ = decode_payload(
            Codec::Postcard,
            FrameKind::Snapshot,
            &encode_value(
                Codec::Postcard,
                &SnapshotBody {
                    view,
                    events: vec![],
                },
            )
            .unwrap(),
        )
        .unwrap();
    }

    #[test]
    fn delta_apply_reconstructs_next_view() {
        let prev = sample_view(0);
        let mut next = prev.clone();
        next.players[0].coins = 3;
        next.turn = 2;
        next.phase = PhaseView::AwaitAction { actor: PlayerId(1) };
        next.actor = PlayerId(1);
        let patches = diff_views(&prev, &next);
        assert!(!patches.is_empty());
        assert!(patches.len() < 8);
        let mut applied = prev;
        apply_patches(&mut applied, &patches).unwrap();
        assert_eq!(applied, next);
    }

    #[test]
    fn opponent_view_hides_influence() {
        let view = sample_view(1);
        assert!(hidden_cards_are_opaque(&view));
        assert!(view.players[0].influences.iter().all(|c| c.is_hidden()));
        assert!(view.players[1]
            .influences
            .iter()
            .all(|c| c.known_role().is_some()));
    }
}
