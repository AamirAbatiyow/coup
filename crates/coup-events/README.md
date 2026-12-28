# coup-events

Append-only typed domain events for Coup, deterministic folding from event 0..N, time-travel inspection at any turn or phase, and a minimal-repro exporter.

Live state is produced only by applying events. `fold(log)` rebuilds the same state from the start of the log.

```bash
cargo test --release
cargo run -p coup-events -- inspect --log game.json --turn 3 --phase await-block
```
