# coup

Online multiplayer Coup card game.

## Chaos harness

`crates/coup-chaos` is a Rust WebSocket chaos proxy and fault-injection test harness.

It injects random frame drops, 50–300ms latency jitter, mid-turn disconnects, duplicate frames, and burst reconnects across 2–6 player games, then checks for deadlocks, corrupted state, and incomplete games.

```bash
cargo test --release
cargo run --release -p coup-chaos -- campaign --seed 14
```

The campaign binary is the rerunnable lever: it boots an in-process Coup server, places the chaos proxy in front of it, plays bot games through the proxy, and prints exact run metrics.
