# Coup

Online multiplayer Coup. One Rust binary serves the rules engine, the WebSocket rooms, and the first-person tabletop.

## Run

```bash
cargo run
```

Open `http://127.0.0.1:3000`. Create a table, share the `/r/CODE` invite, or use **Add bot**. `PORT` overrides the listen port.

## Test

```bash
cargo test
```

The suite covers the seven actions, mandatory Coup at 10 coins, assassination refunds and double loss, Exchange, challenges, blocks, hidden-card projections, card and coin invariants, and multi-client WebSocket games.

## Rules

This build uses base Coup for 2 to 6 players. Two-player games give the starting player 1 coin. Reformation is out of scope.
