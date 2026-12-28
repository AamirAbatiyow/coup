//! Measure payload bytes and encode/decode latency across 10,000 transitions.
//!
//! Decision rule written before the run:
//! postcard player-scoped deltas should use fewer bytes than full JSON snapshots.
//! Latency is reported as median and range of 5 release runs. A gap smaller
//! than the run-to-run spread is no measurable difference.

use std::hint::black_box;
use std::time::Instant;

use coup_proto::codec::{decode_frame, encode_json_text, encode_payload};
use coup_proto::delta::{apply_patches, diff_views};
use coup_proto::model::{Codec, DeltaBody, Payload, PlayerId, Seq, SnapshotBody};
use coup_proto::sync::Outbox;
use coup_proto::trace::{generate_transitions, Transition};

const TRANSITIONS: usize = 10_000;
const PLAYERS: u8 = 4;
const SEED: u64 = 1;
const VIEWER: usize = 0;
const RUNS: usize = 5;

#[derive(Clone, Copy)]
enum StreamKind {
    JsonSnapshot,
    PostcardSnapshot,
    JsonDelta,
    PostcardDelta,
}

impl StreamKind {
    fn name(self) -> &'static str {
        match self {
            StreamKind::JsonSnapshot => "json_snapshot",
            StreamKind::PostcardSnapshot => "postcard_snapshot",
            StreamKind::JsonDelta => "json_delta",
            StreamKind::PostcardDelta => "postcard_delta",
        }
    }
}

struct EncodedStream {
    frames: Vec<Vec<u8>>,
    json_texts: Vec<String>,
    bytes: u64,
}

fn encode_stream(kind: StreamKind, transitions: &[Transition]) -> EncodedStream {
    let mut frames = Vec::with_capacity(transitions.len());
    let mut json_texts = Vec::new();
    let mut bytes = 0u64;
    let mut prev: Option<TableViewAlias> = None;
    let mut seq = Seq::ZERO;
    let mut outbox = Outbox::new(Codec::Postcard, PlayerId(VIEWER as u8), TRANSITIONS + 1);

    for step in transitions {
        seq = seq.next();
        let view = &step.views[VIEWER];
        match kind {
            StreamKind::JsonSnapshot => {
                let payload = Payload::Snapshot(SnapshotBody {
                    view: view.clone(),
                    events: step.events.clone(),
                });
                let text = encode_json_text(seq, &payload).unwrap();
                bytes += text.len() as u64;
                json_texts.push(text);
            }
            StreamKind::PostcardSnapshot => {
                let payload = Payload::Snapshot(SnapshotBody {
                    view: view.clone(),
                    events: step.events.clone(),
                });
                let frame = encode_payload(Codec::Postcard, seq, &payload).unwrap();
                bytes += frame.len() as u64;
                frames.push(frame);
            }
            StreamKind::JsonDelta => {
                let payload = match &prev {
                    None => Payload::Snapshot(SnapshotBody {
                        view: view.clone(),
                        events: step.events.clone(),
                    }),
                    Some(before) => Payload::Delta(DeltaBody {
                        base_seq: Seq(seq.0 - 1),
                        patches: diff_views(before, view),
                        events: step.events.clone(),
                    }),
                };
                let text = encode_json_text(seq, &payload).unwrap();
                bytes += text.len() as u64;
                json_texts.push(text);
            }
            StreamKind::PostcardDelta => {
                let frame = outbox.push(view.clone(), step.events.clone()).unwrap();
                bytes += frame.len() as u64;
                frames.push(frame);
            }
        }
        prev = Some(view.clone());
    }

    EncodedStream {
        frames,
        json_texts,
        bytes,
    }
}

type TableViewAlias = coup_proto::TableView;

fn decode_stream(kind: StreamKind, encoded: &EncodedStream) -> coup_proto::TableView {
    let mut view: Option<coup_proto::TableView> = None;
    match kind {
        StreamKind::JsonSnapshot | StreamKind::JsonDelta => {
            for text in &encoded.json_texts {
                let (_seq, payload) = coup_proto::decode_json_text(text).unwrap();
                apply_payload(&mut view, payload);
            }
        }
        StreamKind::PostcardSnapshot | StreamKind::PostcardDelta => {
            for frame in &encoded.frames {
                let (_parsed, payload) = decode_frame(frame).unwrap();
                apply_payload(&mut view, payload);
            }
        }
    }
    view.expect("stream produced a view")
}

fn apply_payload(view: &mut Option<coup_proto::TableView>, payload: Payload) {
    match payload {
        Payload::Snapshot(body) => *view = Some(body.view),
        Payload::Delta(body) => {
            apply_patches(
                view.as_mut().expect("delta needs a snapshot"),
                &body.patches,
            )
            .unwrap();
        }
        other => panic!("unexpected payload {other:?}"),
    }
}

fn verify_stream(kind: StreamKind, encoded: &EncodedStream, transitions: &[Transition]) -> u64 {
    let mut errors = 0u64;
    let mut view: Option<coup_proto::TableView> = None;
    let payloads: Vec<Payload> = match kind {
        StreamKind::JsonSnapshot | StreamKind::JsonDelta => encoded
            .json_texts
            .iter()
            .map(|text| coup_proto::decode_json_text(text).unwrap().1)
            .collect(),
        StreamKind::PostcardSnapshot | StreamKind::PostcardDelta => encoded
            .frames
            .iter()
            .map(|frame| decode_frame(frame).unwrap().1)
            .collect(),
    };
    for (i, payload) in payloads.into_iter().enumerate() {
        apply_payload(&mut view, payload);
        if view.as_ref() != Some(&transitions[i].views[VIEWER]) {
            errors += 1;
        }
    }
    errors
}

fn time_encode(kind: StreamKind, transitions: &[Transition]) -> u128 {
    let start = Instant::now();
    let encoded = encode_stream(kind, transitions);
    black_box(encoded.bytes);
    start.elapsed().as_nanos()
}

fn time_decode(kind: StreamKind, encoded: &EncodedStream) -> u128 {
    let start = Instant::now();
    let view = decode_stream(kind, encoded);
    black_box(view);
    start.elapsed().as_nanos()
}

fn median(values: &mut [u128]) -> u128 {
    values.sort_unstable();
    values[values.len() / 2]
}

fn main() {
    let gen_start = Instant::now();
    let transitions = generate_transitions(SEED, PLAYERS, TRANSITIONS);
    let gen_ns = gen_start.elapsed().as_nanos();
    assert_eq!(transitions.len(), TRANSITIONS);

    let kinds = [
        StreamKind::JsonSnapshot,
        StreamKind::PostcardSnapshot,
        StreamKind::JsonDelta,
        StreamKind::PostcardDelta,
    ];

    println!("coup-proto 10k transition benchmark");
    println!("seed={SEED} players={PLAYERS} viewer={VIEWER} transitions={TRANSITIONS} runs={RUNS}");
    println!("trace_generate_ns={gen_ns}");
    println!();
    println!("payload_bytes");

    let mut encoded = Vec::new();
    for kind in kinds {
        let stream = encode_stream(kind, &transitions);
        let errors = verify_stream(kind, &stream, &transitions);
        println!(
            "  {} bytes={} frames={} decode_errors={}",
            kind.name(),
            stream.bytes,
            transitions.len(),
            errors
        );
        if errors != 0 {
            eprintln!("decode reconstructed the wrong view for {}", kind.name());
            std::process::exit(1);
        }
        encoded.push(stream);
    }

    println!();
    println!("latency_ns median_of_{RUNS} after one warmup, sides interleaved");

    for (kind, stream) in kinds.iter().zip(encoded.iter()) {
        let _ = time_encode(*kind, &transitions);
        let _ = time_decode(*kind, stream);
    }

    let mut encode_runs: Vec<Vec<u128>> = vec![Vec::with_capacity(RUNS); kinds.len()];
    let mut decode_runs: Vec<Vec<u128>> = vec![Vec::with_capacity(RUNS); kinds.len()];
    for _ in 0..RUNS {
        for (i, kind) in kinds.iter().enumerate() {
            encode_runs[i].push(time_encode(*kind, &transitions));
            decode_runs[i].push(time_decode(*kind, &encoded[i]));
        }
    }

    for (i, kind) in kinds.iter().enumerate() {
        let encode_min = *encode_runs[i].iter().min().unwrap();
        let encode_max = *encode_runs[i].iter().max().unwrap();
        let decode_min = *decode_runs[i].iter().min().unwrap();
        let decode_max = *decode_runs[i].iter().max().unwrap();
        let encode_med = median(&mut encode_runs[i].clone());
        let decode_med = median(&mut decode_runs[i].clone());
        println!(
            "  {} encode_ns_median={} encode_ns_range={}..{} encode_ns_per_transition={} decode_ns_median={} decode_ns_range={}..{} decode_ns_per_transition={}",
            kind.name(),
            encode_med,
            encode_min,
            encode_max,
            encode_med / TRANSITIONS as u128,
            decode_med,
            decode_min,
            decode_max,
            decode_med / TRANSITIONS as u128
        );
    }

    println!();
    print_delta_breakdown(&transitions);
}

fn print_delta_breakdown(transitions: &[Transition]) {
    let mut patches = 0usize;
    let mut phase_patches = 0usize;
    let mut event_count = 0usize;
    let mut prev = &transitions[0].views[VIEWER];
    for step in transitions.iter().skip(1) {
        let next = &step.views[VIEWER];
        let diff = diff_views(prev, next);
        patches += diff.len();
        if diff
            .iter()
            .any(|patch| matches!(patch, coup_proto::Patch::Phase { .. }))
        {
            phase_patches += 1;
        }
        event_count += step.events.len();
        prev = next;
    }
    let deltas = TRANSITIONS - 1;

    let mut prev = transitions[0].views[VIEWER].clone();
    let start = Instant::now();
    for step in transitions.iter().skip(1) {
        let next = &step.views[VIEWER];
        black_box(diff_views(&prev, next));
        prev = next.clone();
    }
    let diff_ns = start.elapsed().as_nanos();

    prev = transitions[0].views[VIEWER].clone();
    let mut bodies = Vec::with_capacity(deltas);
    for (i, step) in transitions.iter().enumerate().skip(1) {
        let next = &step.views[VIEWER];
        bodies.push(DeltaBody {
            base_seq: Seq(i as u32),
            patches: diff_views(&prev, next),
            events: step.events.clone(),
        });
        prev = next.clone();
    }
    let start = Instant::now();
    let mut encoded_bytes = 0usize;
    for body in &bodies {
        encoded_bytes += encode_payload(Codec::Postcard, Seq(1), &Payload::Delta(body.clone()))
            .unwrap()
            .len();
    }
    let postcard_only_ns = start.elapsed().as_nanos();
    black_box(encoded_bytes);

    println!("delta_breakdown");
    println!("  deltas={deltas}");
    println!("  patches_total={patches}");
    println!("  patches_per_delta={:.3}", patches as f64 / deltas as f64);
    println!("  phase_patches={phase_patches}");
    println!("  events_total={event_count}");
    println!("  diff_views_ns={diff_ns}");
    println!("  postcard_encode_prebuilt_deltas_ns={postcard_only_ns}");
}
