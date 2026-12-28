# coup-matchmaker

Sharded in-memory room registry, public lobby directory, and quick-match queue for Coup.

## Run

```
cd crates/coup-matchmaker
cargo test --release -- --nocapture
cargo run --release --example stress
```

`cargo test --release` runs the API tests and the 50,000-operation concurrent stress test. The stress test prints throughput and latency.

## What it stores

- `RoomCode`: four letters `A-Z`. Lookup is a `DashMap` get.
- Private rooms: invite by code. They never appear in `list_public_lobbies`.
- Public rooms: listed while the lobby has an open seat.
- Quick-match: join an open public lobby, otherwise wait in a lock-free queue until `quick_match_size` players are waiting.
- Eviction: lobby idle past `idle_ttl_ms`, empty rooms, and in-progress tables idle past `abandoned_ttl_ms`.

Rooms live in 64 shards, each behind its own `RwLock`. Each room has its own mutex. Player index, lobby index, and tickets are `DashMap`s. The wait queue is a `SegQueue`. Idle eviction reads per-shard activity indexes.

## API

```rust
let mm = Matchmaker::new(MatchmakerConfig::default())?;
let room = mm.create_private_room(PlayerId(1), 4)?;
mm.join(room.code, PlayerId(2))?;
let view = mm.lookup_str("abqx")?;
let lobbies = mm.list_public_lobbies();
let outcome = mm.quick_match(PlayerId(3))?;
let evicted = mm.evict_idle();
```

`Matchmaker` is `Clone` and `Send + Sync`. Share one instance across worker threads.

## Measured stress run

Command: `cargo test --release --test stress -- --nocapture`

Machine: 4 cores. Workload: 8 threads, 8,000 seeded rooms, then 50,000 mixed create/join/lookup/evict ops, then 50,000 lookups, then a concurrent eviction of the remaining 18,000 rooms.

Five release runs of the mixed 50,000-op phase:

- throughput ops/sec: 2,171,519; 2,345,000; 2,205,895; 1,932,118; 1,546,533
- median: 2,171,519 ops/sec
- range: 1,546,533 to 2,345,000 ops/sec

Median-run latencies from that same command:

- create p50 984 ns, p95 1,739 ns, p99 22,488 ns
- join p50 1,695 ns, p95 7,829 ns, p99 112,652 ns
- lookup p50 398 ns, p95 699 ns, p99 953 ns
- lookup burst: 7,715,352 ops/sec, p50 310 ns
- unexpected errors: 0
- eviction wave left 0 rooms

The mixed number is bound by 4 cores and per-room mutexes on join. The lookup burst is the read-path ceiling on this machine.
