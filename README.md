# Coup

Online multiplayer Coup for 2 to 6 players, with a first-person table, painted character portraits, and treasury card backs.

The TypeScript rules live in `packages/coup-engine`. The production table is the Rust workspace in `crates/`. The contract is `docs/COUP_RULES_SPEC.md`.

## Run the Rust server

```bash
npm install
npm run build
cargo run -p coup-server --release
```

Open `http://127.0.0.1:3456`. Create a room, share the 4-letter code or `/r/CODE` link, add a bot if you want a solo table, then start.

The same binary serves `public/`, `/api/rooms`, `/ws`, `/healthz`, `/readyz`, and `/metrics`.

## Run the TypeScript server

```bash
npm install
npm start
```

<<<<<<< HEAD
Open `http://127.0.0.1:3456`. Create a room, share the 4-letter code or `/r/CODE` link, add a bot if you want a solo table, then start. The match view is first-person: your influence sits in the foreground, opponents sit across the far arc, and pending claims resolve on the right-hand stack.

=======
>>>>>>> origin/cursor/rust-multiplayer-server-91e3
## Deploy

Build the static musl image and run it on any host that sets `PORT`:

```bash
docker build -t coup .
docker run --rm -p 8080:8080 coup
```

`fly.toml` and `render.yaml` deploy that image. Optional settings:

- `COUP_SEED` fixes the shuffle for a process.
- `RESPONSE_TIMEOUT_MS` defaults to `90000`. A stalled human is auto-played after that wait.
- `BOT_DELAY_MS` defaults to `850` on the Rust server so bot turns stay readable.
- `PUBLIC_DIR` defaults to `public`.

Rooms stay in memory. A restart drops live games. SIGTERM marks `/readyz` draining and then stops the listener.

## Test

```bash
npm run typecheck
npm test
npm run harness
npm run fuzz
cargo test --release
```

`npm test` builds the engine, runs the edge-case suite, and plays 2,000 seeded games. `npm run harness` boots the TypeScript server and drives WebSocket clients through races, spoofing, duplicate commands, hidden-card leak scans, reconnects, host transfer, a bot game, and 2, 4, and 6 player games with rematch. `cargo test --release` runs the Rust engine, fuzz, bot, and WebSocket suites.

## Table rules on the wire

- Each room applies commands on one serialized actor.
- Every payload is schema-checked. Actions bind to the session, not a client-supplied `playerId`.
- Duplicate `commandId` values from the same seat are ignored.
- Snapshots include `turnId` and `windowId`. Commands may send those fields; a mismatch is rejected as `stale_window`. Older clients that omit them still play.
- Snapshots are player-scoped. Hidden hands, the court deck, and exchange draws never go to other seats or spectators.
- Reconnect with the stored session token in every phase.
- Built-in bots cycle Casual, Tactical, and Shark. Shark samples hidden worlds and runs information-set Monte Carlo search from public information only.
