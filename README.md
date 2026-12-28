# coup

Online multiplayer Coup card game.

## Security crate

`crates/coup-security` holds WebSocket boundary guards: origin checks, per-IP and per-session token buckets, frame size and JSON depth limits, CSPRNG room codes and session tokens, constant-time token comparison, and a hidden-information leak scanner.

```bash
cargo test --workspace
```
