# coup-proto 10,000 transition benchmark

Command:

```
cargo run --release -p coup-proto --bin coup-proto-bench
```

Claim written before the run: postcard player-scoped deltas use fewer payload bytes than full JSON snapshots across 10,000 transitions, and encode plus decode latency is lower.

Fixture: `generate_transitions(seed=1, players=4, count=10000)`. Bytes and latency count player 0 frames only. JSON snapshot is the baseline: one JSON text envelope per transition with the full player view. Postcard delta sends one snapshot, then field patches.

## Bytes

These totals were identical on two consecutive release runs. Decode reconstructed every view. Error count was 0.

| Stream | Total bytes | Bytes / transition |
| --- | ---: | ---: |
| JSON snapshot | 7150500 | 715.05 |
| Postcard snapshot | 662711 | 66.271 |
| JSON delta | 2586752 | 258.675 |
| Postcard delta | 307064 | 30.706 |

Postcard delta is 23.286 times smaller than JSON snapshot (`7150500 / 307064`).

## Latency

Release build, 4 cores, load average 0.91 at the start of the pair of runs. One warmup, then 5 timed runs with the four streams interleaved. Numbers below are the second invocation.

| Stream | Encode median ns | Encode range ns | Encode ns / transition | Decode median ns | Decode range ns | Decode ns / transition |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| JSON snapshot | 70919491 | 70752198..72938085 | 7091 | 97792521 | 96602421..103008348 | 9779 |
| Postcard snapshot | 11421738 | 11306311..11524645 | 1142 | 3118393 | 3070411..3158185 | 311 |
| JSON delta | 30997153 | 30680180..36103618 | 3099 | 36299561 | 34796314..42869761 | 3629 |
| Postcard delta | 14790709 | 14012622..17763163 | 1479 | 1927323 | 1884694..2127031 | 192 |

Postcard delta encode is 4.79 times faster than JSON snapshot encode. Postcard delta decode is 50.74 times faster than JSON snapshot decode. The gaps are larger than the run-to-run spread.

Postcard delta encode is slower than postcard snapshot encode (1479 ns vs 1142 ns per transition). Decode is the reverse.

## Why these numbers

Delta breakdown on the same fixture:

- 9999 deltas after the first snapshot
- 21376 patches, 2.138 patches per delta
- 9999 of 9999 deltas patch `phase`
- 12198 events
- `diff_views` took 6205944 ns on the second run
- postcard encode of already built delta bodies took 3215360 ns

Byte count stops shrinking once every Coup step changes phase. The remaining postcard delta frame still carries a phase patch, other changed fields, events, and the 14-byte header.

Encode of postcard deltas is bound by view diff, cloning, and postcard serialization. Decode of JSON snapshots is bound by `serde_json` parsing of the full view. Decode of postcard deltas is bound by postcard parsing plus patch apply.

The timed encode path rebuilds frames from precomputed views. Trace generation is outside the timer (`trace_generate_ns=15780937` on the reported run). Decode timing applies patches and keeps the final view. Equality checks against the fixture run after the timed section.

## Checklist

1. Why not double? Bytes are limited by a phase patch on every delta. JSON decode time is limited by full-view JSON parsing.
2. Tuned? All sides ran `--release` on the same views.
3. Limits? 10,000 JSON snapshot decodes in 97.8 ms is about 9.8 µs each, which matches serde_json on a sub-kilobyte object. No result beat a hardware ceiling.
4. Errors? 0 decode mismatches on every stream.
5. Reproduce? Bytes matched on both invocations. Latency medians stayed in the same band. JSON snapshot decode median was 100115238 ns then 97792521 ns.
6. Matter? This is the per-transition server-to-client state path. A 4-player table would send one scoped stream per seat.
7. Work happened? The bench exits if any reconstructed view differs from the fixture. `cargo test --release` also replays 10,000 postcard transitions for all 4 seats.
