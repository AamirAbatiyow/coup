# Coup

Online multiplayer Coup for 2–6 players. Text-first table UI, server-authoritative WebSocket rooms, and a pure event-sourced rules engine.

## Run

```bash
npm install
npm start
```

Open [http://localhost:3000](http://localhost:3000). Create a room, share the link or 6-character code, and start when at least two players are seated.

```bash
npm test
npm run typecheck
```

## Play

- Create or join with a display name.
- The host starts the game. Session tokens in `localStorage` restore your seat after refresh.
- Eliminated players stay in the room as spectators.
- After a winner, the host can start a rematch.

## Rules engine

`src/domain` is a pure TypeScript reducer:

- Tagged-union phases make illegal states unrepresentable.
- Each command returns a new state plus domain events, or a typed rejection.
- Hidden cards and deck order never leave the server. Each socket receives a per-player view.

Implemented table rules include Income, Foreign Aid, Coup, Tax, Assassinate, Steal, Exchange, challenge/block windows, two-player starting coins, mandatory Coup at 10+, assassination refunds on a successful challenge, and spectator/rematch flow.
