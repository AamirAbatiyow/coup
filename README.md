# Coup

Online multiplayer Coup for 2 to 6 players. The server owns the rules. Browsers only see each player's own face-down cards.

## Run locally

```bash
npm install
npm run dev
```

Open `http://127.0.0.1:5173`. Create a room, copy the invite link, and have friends join.

For a single process:

```bash
npm run build
npm start
```

The production server listens on `PORT`, default `3000`.

## Play with friends

1. One person creates a room and shares the code or `/r/CODE` link.
2. Each friend joins with a display name.
3. The host starts when 2 to 6 players are seated.
4. A refresh rejoins the same seat from a token stored in the browser.

Rooms live in memory. Restarting the server clears them.

## Rules used here

Standard Coup actions, challenges, and blocks.

- 3 to 6 players start with 2 coins.
- In a 2 player game, the starting player gets 1 coin and the other player gets 2 coins. Cards are still dealt normally, 2 each. The optional 2 player card-pick variant is not used.
- A player with 10 or more coins must Coup.
- Assassination costs 3 coins. A successful challenge of the Assassin claim refunds those coins. A Contessa block does not.
- If the assassination target challenges and loses, they lose 1 influence for the challenge and still suffer the assassination if they have influence left.

## Scripts

- `npm test` runs the rules and server tests.
- `npm run typecheck` checks TypeScript.
- `npm run build` builds the client and server.
