# Coup

Online multiplayer Coup. One Rust binary serves the WebSocket rooms and the static table UI.

## Run

```bash
cargo run -p coup-server --release
```

Open [http://127.0.0.1:8080](http://127.0.0.1:8080). Create a room, share the `/r/CODE` link, and start when two to six seats are filled.

`PORT` sets the bind port. `COUP_STALL_MS` sets the stall timer (default `90000`). `COUP_BOT_DELAY_MS` sets bot think time (default `250`).

## Test

```bash
cargo test --workspace
```

The server tests open real WebSocket clients against an in-process Axum listener. They cover simultaneous challenges, spoofed or malformed commands, hidden-card leaks, mid-phase reconnects, host transfer, bots, rematch, stall auto-pass, and full 2 to 6 player games.

## Architecture

`coup-engine` is a pure state machine. `coup-server` keeps one Tokio actor per room. The room actor owns mutable game state and reads commands from a bounded channel, so rooms never share a game mutex. Each snapshot is projected for one player. Face-down cards stay on that player's socket.
