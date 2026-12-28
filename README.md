# Coup

Online multiplayer Coup for 2 to 6 players. This tree ships the terminal client.

## Terminal client

`crates/coup-tui` is a keyboard-driven Ratatui client. It speaks the same HTTP room API and `/ws` JSON protocol as the browser table, so a terminal seat can join a room with browser friends.

```bash
cargo run -p coup-tui -- --offline --name Aamir --bots 3
cargo run -p coup-tui -- host --port 3456
cargo run -p coup-tui -- --url ws://127.0.0.1:3456/ws --name Mira
```

`--offline` starts a local table against bots and needs no server. `host` serves create, join, bots, and play on port 3456. `--url` joins an existing table, including a browser host on that port.

### Keys

- Menu: `l` local, `o` online
- Online lobby: `c` create, `j` join, `a` add bot, `s` start
- Turn: `1` Income, `2` Foreign Aid, `3` Coup, `4` Tax, `5` Assassinate, `6` Steal, `7` Exchange
- Response: `c` challenge, `b` block, `p` pass
- Prove or reveal: `1` or `2`. Concede with `n`
- Exchange: toggle cards with `1` to `4`, then Enter
- `?` help, `q` quit

Your hand is named. Other seats show `[??]` for face-down influence.

## Protocol

1. `POST /api/rooms` or `POST /api/rooms/{CODE}/join` with `{ "name": "..." }` returns `roomCode`, `playerId`, `sessionToken`, and `joinPath`.
2. Open `ws://host:3456/ws` and send `{ "type": "hello", "sessionToken": "..." }`.
3. The server replies with `welcome`, then player-scoped `snapshot` frames.
4. Play with `{ "type": "command", "commandId": "...", "command": { "kind": "income" } }`. Host messages are `start`, `addBot`, `removeBot`, and `rematch`.

Snapshots include your cards, public coins, revealed influence, the log, and your legal commands. They omit other players' face-down cards and the court deck.

## Test

```bash
cargo test --workspace
```

The suite covers rules, hidden-card projection, protocol parsing, headless Ratatui snapshots, an offline bot game, and a two-client host loopback.
