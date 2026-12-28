# coup

Online multiplayer Coup card game.

## Event-sourcing crate

`crates/coup-events` is a deterministic Coup event log with state folding, time-travel inspection, and a minimal-repro exporter.

```bash
cargo test --release
cargo run -p coup-events -- verify --games 10000
```
