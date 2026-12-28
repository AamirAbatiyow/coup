# coup-proto

Versioned WebSocket protocol for Coup. Binary frames use postcard. JSON text is the fallback. After the first snapshot, each viewer receives only the fields and events that changed. Sequence numbers let a reconnecting client replay missed frames or ask for a fresh snapshot.

## Frame

Every binary frame starts with a 14-byte header. Parsing borrows the payload slice from the input buffer.

| Offset | Size | Field |
| --- | --- | --- |
| 0 | 2 | magic `CP` |
| 2 | 1 | protocol version, currently 1 |
| 3 | 1 | codec: 0 JSON, 1 postcard |
| 4 | 1 | kind |
| 5 | 1 | flags, reserved 0 |
| 6 | 4 | sequence, little-endian u32 |
| 10 | 4 | payload length, little-endian u32 |
| 14 | n | payload |

Kinds: Hello, HelloAck, Snapshot, Delta, Command, Ack, Resync, Error.

## Sync

1. Server sends a player-scoped `Snapshot` at seq 1.
2. Each later change is a `Delta` with `base_seq`, field patches, and new events.
3. Client applies patches only when seq is last_seq + 1.
4. On reconnect the client sends `Resync { last_seq }`. The server replays the history window or sends a snapshot.

Hidden influence is `VisibleCard::Hidden`. Opponent views never carry card id or role.

## Bench

```
cargo run --release -p coup-proto --bin coup-proto-bench
```

The bench plays 10,000 generated transitions and prints payload bytes plus encode and decode latency for JSON snapshots, postcard snapshots, JSON deltas, and postcard deltas. Recorded numbers live in `BENCH.md`.
