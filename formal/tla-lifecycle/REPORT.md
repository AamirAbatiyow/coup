# Formal lifecycle verification report

Machine-checked TLA+ / TLC model of Coup room lifecycle: lobby, play, game over, rematch, host failover, bot substitution, and spectators.

The model is `formal/tla-lifecycle/RoomLifecycle.tla`. It follows the live server in `src/server/index.ts` and deal rules in `packages/coup-engine/src/createGame.ts`.

## Implementation facts encoded in the model

| Server behavior | Source | Model action |
| --- | --- | --- |
| Create room, creator is host, seat starts disconnected | `createRoom` | `CreateRoom` |
| Join as player only before start, max 6 seats | `joinRoom` | `JoinHuman` |
| Join as player after start is rejected; spectate is allowed | `joinRoom` | `Spectate` (no seat append) |
| Hello marks connected; close marks disconnected | socket handlers | `ConnectSeat` / `DisconnectSeat` |
| Host is a connected human; otherwise first connected human in seat order | `transferHost` | `ApplyHostTransfer` |
| Only host may add/remove bots, and only before start | `addBot` / `removeBot` | `AddBot` / `RemoveBot` |
| Only host may start, and only with 2..6 seats | `start` | `Start` |
| Rematch only after `gameOver`, via `startMatch` | `rematch` | `Rematch` |
| `startMatch` rebuilds game from current seats, clears processed ids, redeals | `startMatch` + `createGame` | `DealFromSeats` |
| 2-player starting coins are 1 for the first seat and 2 for the other; 3..6 players start with 2 | `startingCoins` | `StartCoins` |
| Rooms stay in memory until process restart | README / `rooms` map | `Shutdown` -> `Closed` |

`started` stays true after the first start, including `GameOver`. Player join remains closed after the first match. Rematch keeps the same room code and seat roster.

## Bounds checked by TLC

- Humans: `{h1, h2}`
- Bots: `{b1, b2, b3, b4}` so a lobby can fill all 6 seats
- Spectators: `{w1}`
- Rematch epochs: `MaxEpoch = 2` (one start and one rematch)
- Match internals are abstracted to coins, influence, revealed count, deck size, deal epoch, and a challenge/block window

The abstraction is deliberate. Full Coup with 15 identified cards is outside this lifecycle proof. Engine card conservation is covered by the existing engine tests.

## Invariants

### HostAlwaysValid

Whenever a live room has at least one human seat:

- `hostId` names exactly one human seat
- the host is never a bot or spectator
- if any human is connected, the host is a connected human
- host assignment equals the deterministic `transferHost` rule

After create, and while every human is offline, the named host may be disconnected. That matches the server: `transferHost` only reassigns when a connected human exists.

### RematchCleanReset

When `freshDeal` is true, immediately after `Start` or `Rematch`:

- phase is `Playing` and response windows are `none`
- room code equals the code captured at start
- seat roster equals the roster captured at start
- deck epoch equals the current game epoch
- deck size is `15 - 2 * seats`
- every seat has 2 influence, 0 revealed, current card epoch, and published starting coins

Two-player deals use 1 coin for seat 1 and 2 coins for seat 2, matching `createGame`. Later seats in 3..6 player deals start with 2 coins.

### NoPriorGameCards

During `Playing` and `GameOver`, every seated card epoch and the deck epoch equal the current game epoch. A rematch that forgets to redeal leaves a prior epoch in place.

### SpectatorNeverSeatedMidGame

Spectator ids never appear in `seats` or in the start roster. After start, the seat roster is frozen, so a spectator cannot enter turn order mid-match.

### NoZombieRoom

The live Node process keeps rooms in memory so sessions can reconnect. The model treats process shutdown as collection:

- `Idle` and `Closed` rooms have no seats, spectators, host, code, windows, or deal
- live rooms always keep the room code and at least one seat

### BotSeatBounded

Seat count never exceeds 6. During `Playing` and `GameOver`, seat count stays in 2..6. Bot seats and human seats are disjoint.

## Liveness

Checked with weak fairness on `Finish`, `Rematch`, and `Shutdown`:

- `HostFailoverLive`: if a live room has a connected human and the named host is not connected, eventually the host is a connected human or the room closes
- `RematchLive`: from `GameOver` with a connected host and remaining epoch budget, play resumes or the room closes
- `FinishLive`: a playing match eventually reaches `GameOver` or `Closed`
- `CloseLive`: a live room eventually closes under shutdown fairness

## TLC results

Command: `bash formal/tla-lifecycle/run.sh`

Java: OpenJDK 21. TLC: tla2tools 1.8.0 (`TLC2 Version 2026.12.27.014309`).

Clean safety (`RoomLifecycleSafety.cfg`):

- 518,523 states generated
- 86,402 distinct states
- depth 19
- `Model checking completed. No error has been found.`

Clean liveness (`RoomLifecycle.cfg`):

- same 86,402 distinct states
- 4 temporal properties checked
- `Model checking completed. No error has been found.`

Clean revert after mutations: 0 errors, same 86,402 distinct states.

## Mutation proof

Scratch configs live under `formal/tla-lifecycle/scratch/`. The clean module stays unchanged. Mutation flags flip two operators:

1. `MutateSkipHostTransfer = TRUE` — connect/disconnect skip `transferHost`
2. `MutateDirtyRematch = TRUE` — rematch reopens `Playing` and sets `freshDeal`, but leaves coins, windows, deck epoch, and card epochs dirty

### Broken host transfer

TLC error:

```
Error: Invariant HostAlwaysValid is violated.
```

Counterexample (exact TLC trace, abbreviated to the violating step):

1. `CreateRoom` — host `h1`, `h1` disconnected
2. `JoinHuman(h2)`
3. `ConnectSeat(h2)` — `h2` connected, `h1` still disconnected, `host` remains `h1`

Violating state:

```
phase = "Lobby"
host = h1
seats = << [id |-> h1, bot |-> FALSE, connected |-> FALSE],
           [id |-> h2, bot |-> FALSE, connected |-> TRUE] >>
```

A connected human is present, but host privileges stay on the disconnected creator because transfer was skipped.

Full log: `formal/tla-lifecycle/traces/mutation-host-transfer.txt`

### Broken rematch reset

TLC error:

```
Error: Invariant RematchCleanReset is violated.
```

Counterexample:

1. Lobby forms with `h1`, `h2`, spectator `w1`
2. `h2` connects and becomes host (`h1` still offline)
3. `Start` — fresh deal, epoch 1, window `none`, coins `h1=1`, `h2=2`
4. `Finish` — `GameOver`
5. `Rematch` — phase returns to `Playing`, `gameEpoch = 2`, `freshDeal = TRUE`, but `window = "challenge"`, `deckEpoch = 1`, card epochs stay `1`

Violating state:

```
phase = "Playing"
freshDeal = TRUE
window = "challenge"
gameEpoch = 2
deckEpoch = 1
cardEpoch = (h1 :> 1 @@ h2 :> 1 @@ ...)
```

The rematch kept the room code and roster, but it leaked the prior window and prior-game deal epoch.

Full log: `formal/tla-lifecycle/traces/mutation-rematch.txt`

After both mutations, the clean safety config was re-run and reported 0 errors.

## How to reproduce

```bash
# Java 21+ required
bash formal/tla-lifecycle/run.sh
```

`run.sh` downloads `tla2tools.jar` if needed, checks the clean safety and liveness models, runs both scratch mutations, then re-checks the clean safety model.

## Statechart

See `formal/tla-lifecycle/STATECHART.md`.
