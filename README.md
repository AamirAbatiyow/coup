# Coup

Text-first online multiplayer Coup for 2 to 6 players.

The rules live in `packages/coup-engine`. The contract is `docs/COUP_RULES_SPEC.md`.

## Run

```bash
npm install
npm start
```

Open `http://127.0.0.1:3456`. Create a room, share the 4-letter code or `/r/CODE` link, add a bot if you want a solo table, then start.

## Deploy

This is one Node process. It serves the browser UI, the HTTP room API, and the WebSocket table.

```bash
npm ci
HOST=0.0.0.0 PORT=3456 npm start
```

Set `PORT` to the port your host provides. Optional settings:

- `COUP_SEED` fixes the shuffle for a process.
- `RESPONSE_TIMEOUT_MS` defaults to `90000`. A stalled human is auto-played after that wait.
- `BOT_DELAY_MS` defaults to `350`.
- Each socket is token-bucket rate limited. A room's command queue, processed-id map, log, seats, and spectators are capped.
- Reconnect keeps the seat and does not extend the open window deadline.

Rooms stay in memory. A restart drops live games.

## Test

```bash
npm run typecheck
npm test
npm run harness
npm run fuzz
formal/timing-bounds/run.sh
```

`npm test` builds the engine, runs the edge-case suite, and plays 2,000 seeded games. `npm run harness` boots the real server and drives WebSocket clients through races, spoofing, duplicate commands, hidden-card leak scans, reconnects, host transfer, a bot game, and 2, 4, and 6 player games with rematch. `npm run fuzz` plays 100,000 games and checks invariants after every transition. `formal/timing-bounds/run.sh` checks window timeouts, the 90s auto-play, reconnect grace, rate limits, and match-length bounds with Z3 and TLA+.

## Table rules on the wire

- Each room applies commands on one serialized queue.
- Every payload is schema-checked. Actions bind to the session, not a client-supplied `playerId`.
- Duplicate `commandId` values from the same seat are ignored.
- Snapshots are player-scoped. Hidden hands, the court deck, and exchange draws never go to other seats or spectators.
- Reconnect with the stored session token in every phase.
- A timeout callback applies only if the room phase version is unchanged.
- After the match clock, remaining decisions are auto-played.
