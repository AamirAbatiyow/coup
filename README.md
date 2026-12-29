# Coup

Bluff, challenge, and coup your way through a first-person table for 2 to 6 players.

<p align="center">
  <img src="docs/media/hero.gif" alt="A steal aimed across the first-person Coup table" width="900">
</p>

<p align="center">
  <a href="docs/media/targeting.mp4">Watch the targeting clip</a>
  ·
  <a href="docs/media/host-join.mp4">Host and join</a>
  ·
  <a href="docs/media/challenge.mp4">Challenge a tax</a>
  ·
  <a href="docs/media/exchange.mp4">Ambassador exchange</a>
  ·
  <a href="docs/media/winning.mp4">Finish a game</a>
</p>

You sit at a felt table. Your two influence cards stay in your hand. Opponents sit across from you with face-down cards. The Court deck and the treasury sit in the middle. Every claim can be a lie. The last player with a hidden card wins.

This repository is a playable online version of that game. The default server is written in Rust. The browser client talks to it over WebSocket. You can host a room for friends, fill empty seats with bots, or sit down alone against three computer players.

This is an unofficial fan project. It is not affiliated with the publisher of Coup. Card faces, the card back, and the table art in this repository are original to this project.

## The table

<p align="center">
  <img src="docs/media/table-desktop.jpg" alt="Desktop view of the first-person table with Assassin and Captain in hand" width="900">
</p>

<p align="center">
  <img src="docs/media/table-mobile.jpg" alt="Mobile view of a four-player table" width="360">
  &nbsp;
  <img src="docs/media/hand-desktop.png" alt="Assassin and Captain cards in hand" width="280">
</p>

The client is a first-person table. Your cards sit in front of you at readable size. Targeted actions draw an arc from your hand to the chosen rival. Challenge and block prompts open on the resolution rail. Keyboard shortcuts cover the same actions as the tray. The same table stacks on a phone.

<p align="center">
  <img src="docs/media/home-desktop.jpg" alt="Home screen with create room, play versus bots, and join room" width="720">
</p>

## Play with friends

1. Start the server. The steps are in [Run locally](#run-locally).
2. Open the site, enter a display name, and choose **Create room**.
3. Copy the invite link. It looks like `/?room=CODE`. `/r/CODE` opens the same room.
4. Friends open the link, enter a name, and join.
5. The host adds bots if the table is short, then starts. A table needs 2 to 6 seats.

<p align="center">
  <img src="docs/media/host-join.gif" alt="Creating a room, waiting in the lobby, and sitting down at the table" width="860">
</p>

<p align="center">
  <a href="docs/media/host-join.mp4">Full host and join video</a>
</p>

<p align="center">
  <img src="docs/media/lobby-desktop.jpg" alt="Lobby for room ZUXY with copy room code and copy invite link" width="720">
</p>

**Play vs bots** opens a four-seat table at once. You take one seat. Casual, Tactical, and Shark fill the other three, and the game starts.

If the page reloads, the client reconnects with the session stored in the browser. After a winner is declared, the host can start a rematch. The other seats wait for that rematch.

## What a turn looks like

On your turn you take one action. Steal, assassinate, and coup need a target. Choose the action, then choose a rival. The gold arc marks the target.

<p align="center">
  <img src="docs/media/targeting.gif" alt="Aiming a steal at Bot 1, then waiting on the challenge window" width="860">
</p>

<p align="center">
  <img src="docs/media/targeting-desktop.jpg" alt="Gold targeting arc from the local hand to Bot 1" width="860">
</p>

<p align="center">
  <a href="docs/media/targeting.mp4">Full targeting video</a>
</p>

A character claim opens a challenge window. Any other living player may challenge or pass. The first challenge wins the window.

<p align="center">
  <img src="docs/media/challenge.gif" alt="Guest challenges a Duke tax, then the claimant proves Duke" width="860">
</p>

<p align="center">
  <img src="docs/media/challenge-window.jpg" alt="Challenge prompt after Aamir claims Tax as Duke" width="860">
</p>

<p align="center">
  <a href="docs/media/challenge.mp4">Full challenge video</a>
</p>

Ambassador exchange draws two Court cards. Tap a card to keep it. A full hand returns the oldest kept card, and you send the rest back to the Court.

<p align="center">
  <img src="docs/media/exchange.gif" alt="Choosing which cards to keep during an Ambassador exchange" width="860">
</p>

<p align="center">
  <img src="docs/media/exchange-desktop.jpg" alt="Exchange overlay with keep and return trays" width="860">
</p>

<p align="center">
  <a href="docs/media/exchange.mp4">Full exchange video</a>
</p>

When one player remains, the table shows the winner, a short recap of challenges and reveals, and a rematch control for the host.

<p align="center">
  <img src="docs/media/winning.gif" alt="A four-player game ending with a winner overlay and rematch" width="860">
</p>

<p align="center">
  <img src="docs/media/win-desktop.jpg" alt="Game over overlay with winner and bluff recap" width="860">
</p>

<p align="center">
  <a href="docs/media/winning.mp4">Full game-end video</a>
</p>

The **Rules** button on the table opens the in-game reference, with the same five character portraits.

<p align="center">
  <img src="docs/media/rules-desktop.jpg" alt="In-game rules sheet with the five character portraits" width="860">
</p>

## Rules

These rules match the engine in this repository. Reformation, Inquisitor, and team variants are out of scope.

### Goal

The last player who still holds at least one face-down influence card wins. Face-up cards stay on the table. They no longer grant an action or a block.

### Setup

The Court deck holds 15 cards. There are three copies each of Duke, Assassin, Captain, Ambassador, and Contessa.

1. Shuffle the 15 cards.
2. Deal 2 face-down cards to each player.
3. Leave the rest of the deck face-down as the Court.
4. Give each player 2 coins, except in a two-player game. In a two-player game the starting player receives 1 coin and the other player receives 2 coins.
5. The remaining coins form the treasury. The default bank is 50 coins.
6. The starting player takes the first turn.

You may look at your own face-down cards. Other players see only your coin count, your face-up cards, and whether you are still in the game. The Court size is public. Court order is hidden.

### Turn flow

Play moves around the table. On your turn you must take exactly one action. You cannot pass.

If you have 10 or more coins, Coup is the only legal action.

After you declare an action:

1. If the action claims a character, every other living player may challenge that claim.
2. Challenges resolve before blocks, and before the action takes effect.
3. If the claim stands and the action can be blocked, eligible players may block.
4. A block is itself a character claim, so other living players may challenge the block.
5. If the action is still live, it resolves.
6. Play moves to the next living player, unless the game has ended.

The first valid challenge or block in a window wins. A later duplicate from a player who already answered is rejected.

### Actions that claim no character

**Income.** Take 1 coin from the treasury. Nobody can challenge or block Income.

**Foreign Aid.** Take 2 coins from the treasury. Any other living player may block Foreign Aid by claiming Duke.

**Coup.** Pay 7 coins and choose a living rival. That rival loses 1 influence. Nobody can challenge or block Coup. If you have 10 or more coins, you must Coup.

If the treasury holds fewer coins than Income, Foreign Aid, or Tax asks for, you take whatever remains.

### Characters

<table>
  <tr>
    <td align="center" width="20%"><img src="src/client/art/duke.jpg" alt="Duke card art" width="140"><br><strong>Duke</strong></td>
    <td align="center" width="20%"><img src="src/client/art/assassin.jpg" alt="Assassin card art" width="140"><br><strong>Assassin</strong></td>
    <td align="center" width="20%"><img src="src/client/art/ambassador.jpg" alt="Ambassador card art" width="140"><br><strong>Ambassador</strong></td>
    <td align="center" width="20%"><img src="src/client/art/captain.jpg" alt="Captain card art" width="140"><br><strong>Captain</strong></td>
    <td align="center" width="20%"><img src="src/client/art/contessa.jpg" alt="Contessa card art" width="140"><br><strong>Contessa</strong></td>
  </tr>
  <tr>
    <td>Tax for 3 coins. Blocks Foreign Aid.</td>
    <td>Pay 3 coins. The target loses 1 influence.</td>
    <td>Exchange with the Court. Blocks Steal.</td>
    <td>Steal up to 2 coins. Blocks Steal.</td>
    <td>Blocks Assassination.</td>
  </tr>
</table>

**Duke and Tax.** Claim Duke and take 3 coins from the treasury. Other players may challenge the Duke claim. Nobody can block Tax.

**Assassin.** Pay 3 coins to the treasury as you declare, claim Assassin, and choose a living rival. Other players may challenge Assassin. If the claim stands, the target may block by claiming Contessa. If the assassination resolves, the target loses 1 influence.

The 3 coins stay spent if Contessa blocks, or if the target is already out after a failed challenge. The coins return only when the Assassin claim itself fails.

A target who challenges Assassin and loses gives up 1 influence for the failed challenge. If that player still has a hidden card, the assassination continues and can take a second card. The same double loss happens if the target bluffs Contessa and loses that challenge. A player with one card who loses that first challenge is eliminated, and the engine does not ask for a second reveal.

**Ambassador and Exchange.** Claim Ambassador. If the claim stands, draw 2 cards from the Court. You now hold those draws plus your remaining hidden cards. Return exactly 2 cards to the Court. Keep the rest as your hidden influence. A player with 2 hidden cards holds 4 and keeps 2. A player with 1 hidden card holds 3 and keeps 1. Only the exchanging player sees the drawn cards. Other players may challenge the Ambassador claim. Nobody blocks Exchange.

**Captain and Steal.** Claim Captain and choose a living rival. Take up to 2 coins from that rival. A steal from 0 coins takes 0. A steal from 1 coin takes 1. The target may block Steal by claiming Captain or Ambassador. Other players may challenge the Captain claim.

**Contessa.** Contessa has no action of her own. Claiming Contessa blocks an assassination aimed at you. Other players may challenge that Contessa claim.

<p align="center">
  <img src="src/client/art/treasury.jpg" alt="Card back used for hidden influence and the Court deck" width="160">
</p>

The treasury art is the card back. Hidden influence and the Court deck use that back.

### Challenges

Any living player other than the claimant may challenge a character claim. You do not need to hold the claimed card to make the claim.

The challenged player must prove the claim or concede.

- **Prove.** Reveal a hidden card of the claimed role. If you hold two matching cards, you choose which one to reveal. That card returns to the Court, the Court is shuffled, and you draw a replacement. The challenger loses 1 influence. The claim stands.
- **Concede.** You lose 1 influence. The claim fails. You may concede even if you hold the claimed card.

If you cannot show the claimed role, concede is the only legal answer.

If an action claim fails, the action is cancelled. Coins paid as the cost of that action return to the actor. Assassinate is the action that pays up front.

If a block claim fails, the block is cancelled and the original action proceeds, unless a later rule ends the turn.

### Blocks

| Action | Who may block | Legal block claims |
| --- | --- | --- |
| Foreign Aid | Any living player except the actor | Duke |
| Steal | The target, if still alive | Captain or Ambassador |
| Assassinate | The target, if still alive | Contessa |

A block that stands cancels the action. Coins already paid stay spent. If every eligible blocker passes, the action resolves.

A successful block can still be challenged. If that challenge fails, the block stands. If the blocker cannot prove the claimed role and concedes, the block falls and the original action continues.

### Losing influence and elimination

You lose influence by turning one hidden card face-up. If you still hold two hidden cards, you choose which one to reveal. A face-up card stays visible.

A player with no hidden cards is eliminated. That player returns every remaining coin to the treasury. Eliminated players cannot act, challenge, block, prove, or be targeted.

If you have one hidden card and must lose influence, the engine reveals that card with no extra prompt.

### Example round

Four players sit down. Ada starts with 2 coins and holds Duke and Contessa. Ben holds Captain and Assassin. Cho holds Ambassador and Duke. Dee holds Contessa and Captain.

1. Ada claims Duke and takes Tax. Nobody challenges. Ada now has 5 coins.
2. Ben claims Captain and steals from Cho. Cho blocks by claiming Ambassador. Ada challenges the Ambassador block. Cho reveals Ambassador, returns that card to the Court, draws a replacement, and Ada loses 1 influence. The steal stays blocked.
3. Cho takes Foreign Aid. Dee blocks by claiming Duke. Nobody challenges the Duke block. Cho gains nothing.
4. Dee pays 3 coins and claims Assassin against Ben. Ben challenges. Dee holds no Assassin and concedes, so Dee loses 1 influence and the 3 coins return.
5. Ada now has 10 coins after later taxes and income. On Ada's next turn the only legal action is Coup.

The same sequence can go the other way if a claim is true, or if nobody is willing to spend an influence on a challenge.

### Bluff tips

- Challenge when the claim would hurt you more than a lost influence. A Tax that puts someone near Coup is often worth a challenge. A quiet Income is not a claim at all.
- A proved card returns to the Court and is replaced. Proving does not lock that role in your hand for the rest of the game.
- Blocking is also a claim. A false Duke block on Foreign Aid can cost you a card if someone calls it.
- Count face-up cards. There are only three copies of each role. If two Dukes are already face-up, a third Duke claim is harder to believe.
- At 7 coins, Coup is available. At 10 coins, Coup is mandatory. Watch coin totals before you spend a turn on Exchange.

## Run locally

You need Node.js 20 or newer and a current stable Rust toolchain.

```bash
git clone https://github.com/AamirAbatiyow/coup.git
cd coup
npm ci
npm start
```

`npm start` builds the browser client and runs the Rust server. Open [http://127.0.0.1:3456](http://127.0.0.1:3456).

Useful environment variables for the Rust server:

| Variable | Default | Meaning |
| --- | --- | --- |
| `HOST` | `0.0.0.0` | Bind address |
| `PORT` | `3456` | Bind port |
| `BOT_DELAY_MS` | `850` | Pause before a bot acts |
| `RESPONSE_TIMEOUT_MS` | `90000` | Time allowed for a human response window |
| `COUP_SEED` | unset | Optional shuffle seed |
| `PUBLIC_DIR` | `public` | Built client directory |

The TypeScript server is still in the tree:

```bash
npm run start:ts
```

Play against that server the same way. `npm start` uses the Rust server.

## Deploy

The Docker image builds the client with Node, builds `coup-server` as a static musl binary, and serves both from a scratch image on port 8080.

```bash
docker compose up --build
```

Then open [http://127.0.0.1:8080](http://127.0.0.1:8080).

`fly.toml` and `render.yaml` describe the same container. Point the host at `/healthz` for liveness. This repository does not publish a live demo URL.

## Engineering

The browser client is static HTML, CSS, and JavaScript. It renders the first-person table, keeps your hand in view, and sends commands over WebSocket.

The default game server is `crates/coup-server`. It owns rooms, sessions, reconnect, invite links, bot seats, and snapshots. Each snapshot includes only the hidden cards that viewer is allowed to see. Court order stays off the wire.

`crates/coup-engine` is the Rust rules engine. `packages/coup-engine` is the TypeScript engine used by the harness, the parity suite, and the older TypeScript server.

`crates/coup-bot` plays the three bot seats:

- **Casual** and **Tactical** use a heuristic policy.
- **Shark** uses information-set Monte Carlo tree search over 6 sampled worlds, with a search depth of 10.

`npm start` runs the Rust server. `npm run start:ts` runs the TypeScript server.

### Tests

```bash
npm run typecheck
npm test
npm run harness
npm run test:parity
cargo test --release --locked
npx playwright install chromium
npm run test:e2e
```

`npm test` runs the TypeScript engine suite and a 2000-game smoke fuzz. The harness plays full 2-player, 4-player, and 6-player games, including reconnect, hidden-card leak checks, and bots. The parity suite records TypeScript traces and asks the vendored Rust engine to replay them, then checks protocol cases. `cargo test --release --locked` runs the Rust engine, bots, and WebSocket server tests. Playwright starts the Rust server unless `E2E_SERVER=ts` is set, then covers solo play, a two-browser friend table, and a mobile viewport.

GitHub Actions runs the Node suite, the Rust tests, and Playwright on every push and pull request.

### Formal verification

```bash
./scripts/verify-formal.sh
./scripts/verify-formal.sh --full
```

The default gate is the pull-request check. It runs bounded TLC, Z3 inductive proofs with a short bounded-model-checking horizon, Lean 4 proofs, and live TypeScript witnesses. `--full` re-runs the exhaustive TLA+ core graph, the WebSocket reconnect graph, and the original Z3 horizons.

The gate checks these properties of the engine and the live projection:

- The 15 character cards stay a partition of hands, revealed piles, the Court deck, and Ambassador Exchange draws. Each role stays at exactly 3 copies.
- Player coins and the treasury never drop below 0. Coin totals stay equal to the bank.
- A player with 10 or more coins may only Coup.
- A viewer sees only their own hidden cards. Permuting another seat's hidden cards, or the Court deck order, does not change any other snapshot.
- At most one challenge or block wins a response window.
- Retrying a `commandId` never applies its effect twice.
- Ambassador Exchange draws 2 and returns 2. Hand size, deck size, and the card multiset stay the same.
- An open human window closes within `RESPONSE_TIMEOUT_MS`, so a stalled table still moves.

GitHub Actions runs the default gate on every pull request. See [formal/README.md](formal/README.md) for the layout and the bounds.

## License and attribution

The Rust workspace declares the MIT license. This project is an unofficial fan implementation of Coup. It is not affiliated with the publisher of Coup, and it does not use the publisher's rulebook text or artwork.
