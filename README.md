# coup

Online multiplayer Coup card game.

## coup-proto

`crates/coup-proto` is the versioned wire protocol: postcard binary frames, JSON fallback, player-scoped deltas, and sequence-based reconnect.

```
cargo test --release
cargo run --release -p coup-proto --bin coup-proto-bench
```
