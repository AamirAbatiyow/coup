# coup

Online multiplayer Coup card game.

## `coup-transport`

`crates/coup-transport` is the WebSocket transport for room actors.

- Ping and pong liveness checks.
- A disconnect grace period that absorbs mobile jitter and brief flaps.
- A bounded outbound queue per client. `Transport::try_send` and `Transport::try_broadcast` never wait on socket IO.
- Optional per-message deflate with a size threshold.

```
cargo test --release
```

Connect with `ws://host/?session=<token>` to resume during grace. The first server frame is a JSON welcome with `clientId`, `session`, and `resumed`. Later application payloads are binary.
