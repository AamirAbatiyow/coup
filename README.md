# coup

Online multiplayer Coup card game.

## coup-engine

`crates/coup-engine` is a pure Rust rules engine for official 2 to 6 player Coup.

```
cargo test
cargo test --release
cargo bench -p coup-engine
```

`cargo test` runs the unit tests and a 2,000-game smoke fuzzer. `cargo test --release` runs the same unit tests and a 1,000,000-game fuzzer. The fuzzer checks 15-card conservation, coin totals, deadlocks, and hidden-info projection after every transition.

`project_for_player(&state, player_id)` is the client view. `GameState` is not serializable. Opponent face-down cards and Court deck order are absent from `PlayerView`.
