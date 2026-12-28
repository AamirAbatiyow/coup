# coup

Online multiplayer Coup card game.

This branch adds a Rust workspace with a compact Axum WebSocket server and `coup-bench`, a load, latency, and soak generator.

## Crates

- `crates/coup-core`: rules engine, player views, JSON and bincode codecs
- `crates/coup-server`: Axum WebSocket rooms
- `crates/coup-bench`: tokio-tungstenite load generator

## Run

```
cargo test --workspace
cargo build --release -p coup-server -p coup-bench
./target/release/coup-server --bind 127.0.0.1:8080 --lock per-room --codec bin
```

## Bench

```
./scripts/run-bench.sh bench-out
```

The script builds release binaries, then measures baseline (`--lock global --codec json`) and tuned (`--lock per-room --codec bin`) at 1000 rooms. Each load side runs 5 times.

Single runs:

```
./target/release/coup-bench load --rooms 1000 --players 4 --seconds 12 --server-bin target/release/coup-server
./target/release/coup-bench ping --clients 4000 --seconds 5 --server-bin target/release/coup-server
./target/release/coup-bench mem --rooms 1000 --players 4 --server-bin target/release/coup-server
./target/release/coup-bench soak --rooms 250 --players 4 --seconds 20 --server-bin target/release/coup-server
./target/release/coup-bench codec --iters 20000
```

`docs/BENCH.md` records the measured numbers from this machine.
