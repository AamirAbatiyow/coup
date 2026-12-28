# TLC report: hidden-information non-interference

Date: 2026-12-28  
Tool: TLC2 Version 2026.12.27.014309 (`tla2tools.jar` v1.8.0, SHA1 `125b1b2e65ce3d6568a7a0d4b6305f3b64ecd23b`)  
Java: OpenJDK 21

## Result

The clean model completed with **0 errors**.

| Check | Outcome |
| --- | --- |
| `NoSecretLeakToOpponentsInv` | Holds on every reachable state of both worlds |
| `NoDeckOrderLeakInv` | Holds; deck ids never appear in a client frame; exchange draws appear only for the active Ambassador |
| `SpectatorIsolationInv` | Holds; spectator `you.cards` is empty and no unrevealed id is present |
| `NonInterferenceInv` | Holds; permuting hidden cards leaves every non-owning view bit-for-bit identical |
| Mutation (`Leak <- TRUE`) | Fails `NoSecretLeakToOpponentsInv` |
| Clean recheck after mutation | 0 errors |
| TypeScript replay of TLC traces | Passes against `projectStateForPlayer` and `buildSnapshot` |

## Bounds

| Parameter | Value |
| --- | --- |
| Players | 2 (`A`, `B`) plus spectator `S` |
| Cards | 6 unique ids `card-0`..`card-5` (projection does not depend on the 15-card multiset) |
| Worlds | W1 canonical deal; W2 hidden permutation of W1 |
| Permutations | `swapA`, `swapB`, `revDeck`, `swapB_revDeck`, `swapHands_revDeck` |
| `MaxDepth` | 8 actions after Init |
| Shuffle stand-in | rotate-after-append; deck order is unobservable except to the exchanging actor |
| Starting coins | 2-player rule: A=1, B=2, treasury=47, bank=50 |

The model uses the real phase tags: `lobby`, `awaitAction`, `awaitActionChallenge`, `awaitProve`, `awaitBlock`, `awaitBlockChallenge`, `awaitLoseInfluence`, `awaitExchange`, `gameOver`. Reconnect and spectator observation are explicit room actions matching `hello` / spectator `broadcast()`.

## States checked (clean model)

From the clean TLC run:

- 190495 states generated
- 56995 distinct states
- complete graph depth 9
- fingerprint collision estimate 4.1E-10 (optimistic)
- TLC: `Model checking completed. No error has been found.`

A clean recheck after the mutant produced the same 190495 / 56995 counts and 0 errors.

## Coverage map

Reachability was confirmed by TLC invariant probes on the clean model (`IF room.started THEN g1.phase.kind # "<phase>" ELSE TRUE` fails when the phase is reached) and by the deterministic tour in `NonInterferenceTour.tla`.

| Surface | How it is covered | Evidence |
| --- | --- | --- |
| Lobby | Init + spectator observe before `Start` | Tour states 1–2; lobby snapshots have empty `you.cards` |
| Turn start | `Start` deals and enters `awaitAction` | Tour state 3; probe of `awaitAction` |
| Action declaration | `tax`, `foreignAid`, `exchange`, plus income/steal/assassinate/coup in the free model | Tour `tax` / `foreignAid` / `exchange` |
| Challenge | `awaitActionChallenge` then `challenge` | Tour states 4 and 11 |
| Prove | `awaitProve` | Tour state 5 |
| Block | `awaitBlock` then `block` | Tour state 8 |
| Block challenge | `awaitBlockChallenge` | Tour state 9 |
| Lose influence | `awaitLoseInfluence` then reveal | Tour state 6 |
| Ambassador Exchange | draw-2 into `awaitExchange`, actor-only visibility, return-2 | Tour states 12–14 |
| Reconnect snapshot | `didReconnect` during `awaitExchange` | Tour state 13 |
| Spectator view | spectator frames on every state | Tour `didSpectate`; `SpectatorIsolationInv` |
| Game over | reachable inside `MaxDepth = 8` | TLC probe: invariant `phase.kind # "gameOver"` violated |

The TypeScript replay walked all 15 tour states and required every row above except game over (the tour is a covering path, not an exhaustive game-over search). Game over is covered by the free TLC model.

## Projection boundary (1-to-1)

`Projection.tla` mirrors the implementation:

- Opponent influences project to `{visibility: "hidden"}` with no id or role (`project.ts`).
- Own influences project to `{visibility: "visible", id, role}`.
- `awaitExchange.drawn` is visible only to `phase.actor`.
- Wire snapshots omit opponent hands; `players[]` exposes coins, influence count, and revealed cards only (`snapshot.ts`).
- `you.cards` / `you.exchangeDrawn` are filled only for the viewing player.
- Spectators receive `cards: []` and `exchangeDrawn: null`.
- `legal` is computed only for the viewing player, matching `legalMovesForPlayer`. Exchange `returnCards` is the only legal payload that carries card ids, and only the actor receives it.
- Broadcast is per seat and per spectator, matching `src/server/index.ts`.

## Non-interference statement

Two worlds start from the same public lobby. `Start` deals W1 from the canonical hidden assignment and W2 from a permutation of opponent hands and/or Court Deck order. Both worlds then apply the same command. For every viewer `v`, if the ordered secrets `v` is allowed to see are equal in both worlds, `BuildSnapshot` for `v` is equal. Owners may see their own permuted hands; non-owners may not observe the permutation.

## Mutation proof

Scratch variant: `NonInterferenceMutant.tla` with `Leak <- TRUE`.

Injected bug: `BuildSnapshot` appends every seat's unrevealed influences onto the public `players[i].revealed` list as visible `{id, role}` cards.

TLC BFS (shortest counterexample):

1. Lobby, `Leak` snapshot still empty of cards. Invariant holds.
2. `Start` deals hidden hands. The leaky broadcast writes `card-2` / `card-3` (B's unrevealed influences) into A's frame. `NoSecretLeakToOpponentsInv` fails.

Trace length: 2 states. The unified gate writes the JSON dump to
`formal/.cache/ni-traces/mutant-counterexample.json` and the TLC log to
`formal/.cache/out/ni-mutant.log`.

The clean config (`Leak <- FALSE`) was rechecked afterwards: 0 errors.

The conformance test also feeds the mutant counterexample's dealt state through the **real** `buildSnapshot` and confirms the implementation itself does not emit those ids.

## Conformance replay

`conformance/replay-traces.ts` loads `formal/.cache/ni-traces/tour.json`, rebuilds each TLC game state, and calls:

- `projectStateForPlayer`
- `hiddenCardIdsForViewer`
- `buildSnapshot`
- `assertNoHiddenLeak`

It checks leak freedom, spectator isolation, owner visibility of own cards, exchange-draw isolation, and two-world non-interference on the real functions.

## How to reproduce

```bash
./scripts/verify-formal.sh
```

CI: `.github/workflows/formal-verification.yml`.
