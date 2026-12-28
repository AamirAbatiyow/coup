# Coup

Online multiplayer Coup for 2–6 players. Create a room, share a `?room=CODE` invite, or jump straight into a 4-player table against bots.

## Play locally

```bash
npm install
npm start
```

Open `http://127.0.0.1:3456`. **Play with Friends** creates a room and shows a big code plus **Copy Invite Link**. Friends who open that link get the room prefilled. **Solo Quick-Play vs Bots** starts a 4-player table immediately. Refreshing mid-game restores your seat from `sessionStorage`.

## Deploy

One Node process serves the UI, HTTP room API, and WebSocket table.

```bash
docker compose up --build
```

Fly.io: `fly deploy`. Render: use the included `render.yaml` blueprint. Set `PORT` if the host provides one. Rooms live in memory, so a restart drops live games.

Optional settings: `COUP_SEED`, `RESPONSE_TIMEOUT_MS` (default `90000`), `BOT_DELAY_MS` (default `350`).

## Test

```bash
npm test
npm run typecheck
npm run harness
npx playwright install --with-deps chromium
npm run test:e2e
```

`npm test` builds the engine, runs the edge-case suite, and plays 2,000 seeded games. `npm run harness` boots the real server and drives WebSocket clients through races, reconnects, hidden-card leak scans, and rematch. `npm run test:e2e` covers solo play, friend invites, challenge/block/exchange, refresh reconnect, and desktop/mobile layout.
