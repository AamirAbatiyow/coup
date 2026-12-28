# Formal verification guide

This document says what `./scripts/verify-formal.sh` checks, under which bounds, and what it leaves out. The project-local skill is `.cursor/skills/verify-coup/SKILL.md`.

## What is verified

The unified Coup table promises five things that tests alone do not exhaust:

| Property | Plain meaning | Harm if it breaks |
| --- | --- | --- |
| Card conservation | The 15 character cards stay accounted for after every legal transition. | Prove, Exchange, or influence loss invents or drops a card. |
| Hidden-info non-interference | A seat sees its own face-down cards and public facts. Other hands, deck order, and someone else's Exchange draws stay hidden. | A player reads an opponent's cards off the wire. |
| Challenge/block race safety | The room queue applies one command at a time. The first valid challenge or block wins. Later duplicates are rejected. Duplicate `commandId` values are ignored. | Two challenges resolve, or a late block rewrites a finished action. |
| Mandatory 10-coin Coup | A player with 10 or more coins may only Coup. | A rich player stalls the table with Income. |
| Assassinate double-loss | A target who challenges Assassinate and loses, or who bluffs Contessa and loses, can lose a second influence if still alive. A 1-influence target is eliminated with no second prompt. | Assassination becomes weaker than the published rules. |

Two tools check those promises:

1. **TLC 1.8.0** model-checks five TLA+ designs in `formal/tla/`. TLA+ is the right tool here because the dangerous cases are orders of steps: two challenges arriving together, a challenge resolving before a block, assassination continuing after a failed challenge.
2. **Live TypeScript checks** in `formal/ts/conformance.ts` import the real engine (`apply`, `legalMoves`, `checkInvariants`, `projectStateForPlayer`) and boot the real server. TypeScript has no production model checker in this repo, so the live checker enumerates commands, walks a bounded graph of legal moves, and runs one concurrent WebSocket race. That ties the models to the code.

## How to run

```bash
./scripts/verify-formal.sh
```

The script needs Node 20+, npm, Java, and the vendored `formal/vendor/tla2tools.jar` (SHA-256 `660e7b331afbf57249801377f8352d12d953c838bf94e1dedd6b4c42bc6766c8`). GitHub Actions runs the same script on every pull request via `.github/workflows/formal-verification.yml`.

Read TLC output with `/statechart`. A pass is `Model checking completed. No error has been found.` plus a JSON line from the TypeScript checker with `"ok": true`.

## Bounds

| Check | Bound |
| --- | --- |
| `ChallengeBlockRace.tla` | 3 seats, 4 submitted commands, queue length 2, 2 command ids |
| `MustCoup.tla` | coins 0..12, one attempted action |
| `AssassinateDoubleLoss.tla` | target starts with 1 or 2 influence; actor may or may not hold Assassin |
| `CardConservation.tla` | 3 players, 15 cards as counts, 8 steps |
| `HiddenInfo.tla` | 2 seats, 2 hidden cards each, 2-card deck, opponent Exchange |
| Live TypeScript BFS | 3-player setups, depth 4–6, a few hundred to about a thousand states |
| Live command agreement | every candidate command from every seat is compared with `legalMoves` |
| Live server race | 3 WebSocket clients, two concurrent challenges, duplicate `commandId` |

A pass covers those bounds. It does not prove every 6-player game, every shuffle, or every timer interleaving.

## Assumptions

- One `apply` call is one indivisible engine step. The server never overlaps two `apply` calls in the same room because `enqueue` serializes them.
- `projectStateForPlayer` is the only player-facing engine view. Snapshots are built from that projection plus public seat metadata.
- The rules contract is `docs/COUP_RULES_SPEC.md`. Reformation and Inquisitor are out of scope.
- Randomness from `createRng` is treated as an oracle. The checks do not prove shuffle quality.
- The live checker uses fixed setups and a fixed RNG seed. Hidden-info checks scan serialized projections for hidden card ids.

## What is out of scope

- Reformation, Inquisitor, and team variants
- UI layout, CSS, and client-only rendering bugs
- Liveness of human timers (`RESPONSE_TIMEOUT_MS`) beyond the server auto-play path already covered by the harness
- Host transfer, reconnect, and bot policy, except where they share the serialized queue
- Cryptographic strength of session tokens
- Performance and denial-of-service from oversized payloads
- An unbounded proof over every 2–6 player game

## Able to fail

A check that has never failed proves nothing. The hand-off run comments out the `mustCoup` guard in `applyAction`, confirms `./scripts/verify-formal.sh` exits non-zero, then reverts that scratch edit and confirms the script exits 0.

If a later change makes the script pass on a broken engine, the skill or the checker has drifted. Repair the verification, not the property.

## When the code changes

If a covered file in the skill's coverage map changes, rerun `./scripts/verify-formal.sh`, update any model or checker step that no longer matches the code, and move the skill's sync commit only after that rerun. Use `/maintain-formal-verification-skill` when covered code changed without a recheck.
