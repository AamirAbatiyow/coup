# FV14: TypeScript fast-check stateful model checking

This report covers the formal suite in `formal/ts-modelcheck/`. The suite drives the real `@coup/engine` sources and the real room server from `src/server/index.ts`. It does not use mocks.

## Scope

The system under test is the unified online Coup tree on `cursor/unified-online-coup-ea3c`:

- Engine exports loaded from `packages/coup-engine/src`: `apply`, `createGame`, `createGameFromSetup`, `createRng`, `projectStateForPlayer`, `hiddenCardIdsForViewer`, `legalMoves`, `checkInvariants`
- Server export `startServer`, which owns the in-memory room manager, command queue, `commandId` idempotency map, and player/spectator snapshots

The oracle is a separate TypeScript implementation of `docs/COUP_RULES_SPEC.md`. It does not import engine transition, projection, or legal-move code.

## Method

`fast-check` builds command traces with `fc.commands` and executes them with `fc.modelRun` (engine) and `fc.asyncModelRun` (live server).

Engine traces start from:

- random 2 to 6 player deals
- crafted setups, including actors with 10 or more coins
- steal-bait setups whose victim holds 0 or 1 coin

Each engine step applies the same player/command pair to the oracle and the real engine. After every step, including rejected commands, the suite asserts:

- 15 cards and exactly 3 copies of each role
- non-negative integer coins and exact coin deltas versus the oracle
- mandatory Coup when the actor holds 10 or more coins
- hidden-info non-interference on every player projection
- exact state, legal-move, and rejection-code equivalence with the oracle

Server traces boot `startServer` on an ephemeral port, create a real room over HTTP, seat 2 to 6 WebSocket players plus a spectator, and start the match. Commands travel through the real room queue. After every step the suite asserts:

- snapshot observables match the oracle
- no hidden card id appears in any player or spectator snapshot
- a repeated `commandId` from the same seat leaves every snapshot unchanged

The shuffle RNG is reimplemented independently so traces stay comparable. Card ids follow the engine's public `card-N` identity so Exchange commands address the same objects.

## Results

Default `run.sh` execution on this branch:

| Suite | Runs | Checked transitions |
| --- | --- | --- |
| Engine random deals | 1000 | 20032 |
| Engine crafted / steal-bait setups | 375 | 7569 |
| Live `startServer` rooms | 40 | 361 |
| Total | 1415 traces | 27962 |

The real engine and server passed. No oracle weakening was required.

## Mutation proof

`verify-mutants.ts` copies `packages/coup-engine/src` to a temp directory, applies one mutation, and reruns the engine model checker. The real tree is checked first.

| Id | Mutation | Caught | Shrunk witness |
| --- | --- | --- | --- |
| M1 | Project every face-down influence as visible | yes | initial 2-player deal leaked P2 cards to P1 |
| M2 | Disable mandatory Coup at 10+ coins | yes | crafted actor with 14 coins successfully took Income |
| M3 | Steal a flat 2 coins | yes | steal from a 0-coin victim produced `-1` coins |
| M4 | Prove without drawing a replacement | yes | prove left the claimant short one influence |
| M5 | Reveal Exchange draws to every viewer | yes | non-actor projection showed drawn card ids |

Result: **5/5 mutants caught**, real repository **passed**.

## How to run

```bash
bash formal/ts-modelcheck/run.sh
```

Useful overrides: `FC_ENGINE_RUNS`, `FC_ENGINE_COMMANDS`, `FC_SERVER_RUNS`, `FC_SERVER_COMMANDS`, `FC_MUTANT_RUNS`.

## Findings

The rules engine and room snapshots held the checked invariants on every generated trace. One suite constraint is protocol-level rather than a rules defect: the WebSocket schema rejects `influenceIndex > 3` as `malformed` before the engine sees the command. Server traces therefore generate schema-valid indexes, while engine traces still send out-of-range indexes to `apply`.
