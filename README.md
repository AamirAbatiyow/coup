# Coup

Text-first online multiplayer Coup.

## Run

```bash
npm install
npm start
```

Open `http://127.0.0.1:3456`. Create a room, share the 4-letter code or `/r/CODE` URL, then start when 2 to 6 players are seated.

## Test

```bash
npm test
```

`npm test` runs engine checks, then an adversarial harness that boots the real server and drives 2 to 6 WebSocket clients through races, spoofing, hidden-card leak scans, reconnects, full games, and rematch.

## Protocol notes

- Each room applies commands on a single serialized queue.
- The WebSocket boundary validates every payload and binds actions to the session, not a client-supplied `playerId`.
- Snapshots are player-scoped. Hidden hands, the court deck, and exchange pools never go to other seats or spectators.
- Reconnect with the stored session token, including mid-challenge and mid-exchange.
