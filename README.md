# Coup

Online multiplayer Coup for 2–6 players. First-person arena UI, authoritative server, deterministic seeded engine.

## Rules implemented

- 15 cards: 3 each of Duke, Assassin, Captain, Ambassador, Contessa
- 2 face-down influence and 2 coins each
- **Official 2-player starting-coin rule:** the starting player begins with **1 coin**; the other player begins with **2**. This is the standard rulebook adjustment, not the optional 2-player draft variant.
- Actions: Income, Foreign Aid, Coup, Tax (Duke), Assassinate (Assassin), Steal (Captain), Exchange (Ambassador)
- Mandatory Coup at 10+ coins
- Challenges resolve before blocks
- Only the target blocks Steal or Assassinate; any living player may block Foreign Aid or challenge a character claim
- Successful challenge of an action refunds Assassination coins; a Contessa/Captain/Ambassador/Duke block does **not** refund
- Failed Contessa defense, or a lost challenge against a real Assassin, can cost two influence in one turn
- Ambassador Exchange draws 2, keeps the same number of face-down cards, and returns 2
- Eliminated players become spectators; last player with influence wins
- Rematch: previous winner starts

## Play

```bash
npm install
npm start
```

Open `http://localhost:3000`. Create a room, share the invite link, or click **Add Bot** to fill a seat and test solo.

The table is first-person: opponents sit across a tilted felt, your influence sits in front of you. Each role has a unique shape, pattern, and name. Speed-play keys: `1`–`7` for the seven actions, `C` challenge, `B` block, `P` pass, `Q W E R T` to pick a target.

Reconnect uses a session token stored in the browser. The server never sends other players' face-down cards, Court order, or the seed until the game ends.

## Verify

```bash
npm test
npm run typecheck
npm run simulate -- 1000
```

Any finished game can be replayed from its seed plus command log (`replayGame` in `src/domain/engine.ts`).
