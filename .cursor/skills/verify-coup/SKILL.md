---
name: verify-coup
description: Formally verify Coup card conservation, hidden-info non-interference, challenge/block race safety, mandatory 10-coin Coup, and assassinate double-loss. Use when changing the engine, projection, server command queue, or when asked to run /verify-coup.
---

# Verify Coup

This skill checks the promises that hurt a live Coup table when they break: cards vanishing or duplicating, hidden hands leaking, two challenges both winning, a rich player skipping Coup, or assassination skipping its second influence loss.

A test checks the games someone thought to write. This check explores every interleaving in a bounded TLA+ model and then drives the real TypeScript engine and room queue.

## When to use it

Use this skill when a change touches any file in the coverage map, when a rules bug is suspected, or when asked to run `/verify-coup`. Skip it for UI copy, CSS, or bot flavor text that does not change commands, snapshots, or engine transitions.

## Properties

1. **Card conservation.** The 15 character cards stay a partition of live influences, face-up cards, the Court deck, and pending Exchange draws. Harm if broken: a player proves with a card that no longer exists, or Exchange invents a role.
2. **Hidden-info non-interference.** A seat's projection and wire snapshot show that seat's own face-down cards and public facts only. Changing another player's hidden cards or deck order must not change the observer view. Harm if broken: a player sees an opponent's Duke and challenges perfectly.
3. **Challenge/block race safety.** The room queue applies one command at a time. The first valid challenge or block in a window wins. Later challenges, blocks, or passes from a player who already responded are rejected. Duplicate `commandId` values from the same seat are ignored. Harm if broken: two challenges resolve, or a late block cancels an action that already resolved.
4. **Mandatory 10-coin Coup.** A living actor with 10 or more coins may only Coup. Every other action is rejected with `mustCoup`. Harm if broken: a rich player Farms income forever and the table stalls.
5. **Assassinate double-loss.** Assassinate costs 3 on declare. If the target challenges and loses, the target loses 1 influence. If the target still has influence, the assassination continues and can remove a second influence. If the target had 1 influence, the target is eliminated and the engine does not prompt a second reveal. A failed Contessa bluff has the same double-loss shape. A failed Assassin claim refunds the 3 coins. Harm if broken: a target who lost a challenge still survives a true assassination, or a blocked bluff still kills.

## Coverage map

Sync commit: `75e5522637e4203c24f53263fcc702a5444de5d9`

| File | Functions / symbols | Properties |
| --- | --- | --- |
| `packages/coup-engine/src/apply.ts` | `apply`, `applyAction`, `applyChallenge`, `applyPass`, `applyBlock`, `applyProve`, `applyConcede`, `applyReveal`, `applyReturnCards`, `loseInfluence`, `revealInfluence`, `proveClaim`, `refundAssassinate`, `resolveAction` | 1, 3, 4, 5 |
| `packages/coup-engine/src/legalMoves.ts` | `legalMoves`, `actionCommands` | 3, 4 |
| `packages/coup-engine/src/invariants.ts` | `checkInvariants` | 1 |
| `packages/coup-engine/src/query.ts` | `collectAllCards`, `claimedRoleForAction`, `legalBlockRoles` | 1, 3, 5 |
| `packages/coup-engine/src/project.ts` | `projectStateForPlayer`, `hiddenCardIdsForViewer` | 2 |
| `packages/coup-engine/src/createGame.ts` | `createGame`, `createGameFromSetup` | 1 |
| `packages/coup-engine/src/types.ts` | `MUST_COUP_COINS`, `COUP_COST`, `ASSASSINATE_COST`, `CARD_COUNT` | 1, 4, 5 |
| `src/server/index.ts` | `enqueue`, `applySeatCommand`, `handleSocketMessage` commandId map | 2, 3 |
| `src/shared/snapshot.ts` | `buildSnapshot`, `assertNoHiddenLeak`, `findLeakedCardIds` | 2 |
| `docs/COUP_RULES_SPEC.md` | rules contract | 1–5 |

TLA+ models, with the code they describe named in each module comment:

- `formal/tla/CardConservation.tla`
- `formal/tla/HiddenInfo.tla`
- `formal/tla/ChallengeBlockRace.tla`
- `formal/tla/MustCoup.tla`
- `formal/tla/AssassinateDoubleLoss.tla`

Live checker: `formal/ts/conformance.ts`

## Run

From the repo root:

```bash
./scripts/verify-formal.sh
```

That command installs Java if needed, checks the pinned `formal/vendor/tla2tools.jar` (TLA+ tools 1.8.0), runs TLC on every model, builds `@coup/engine`, and runs the live TypeScript checker. Exit 0 means every invariant in scope held. Any other exit is a failure.

`npm run verify:formal` is the same command.

## Read TLA+ results with `/statechart`

Read every TLC result with the pstack `/statechart` skill. When an invariant fails, `/statechart` shows the shortest path in plain words. When the check passes, `/statechart` draws how the model moves between states. Do not treat a raw TLC trace as the hand-off; translate it through `/statechart` first.

A TLC `Error: Invariant X is violated` is a failed property. A TLC parse or semantic error is a broken model, not a Coup bug. A deadlock error means a terminal state has no stutter step; that is a modeling error unless the real engine can also stick with no legal command.

## Real bug or modeling error

Replay every counterexample on the real code, one step per action, using `apply` in `packages/coup-engine/src/apply.ts` or a WebSocket client against `startServer`.

- If every step of the trace can happen in the current code, it is a real bug. Report the steps in Coup words, name the file and function, and do not weaken the property to make TLC pass.
- If a step cannot happen in the code, the model or the live checker is wrong. Fix the verification so it matches the code, then rerun. Typical modeling errors: a TLA+ action that applies two engine commands at once, a queue that is not serialized, or a projection that reveals a card the real `projectStateForPlayer` still hides.
- If TLC passes and the TypeScript checker fails, trust the TypeScript checker. The live checker imports the real engine. TLC checks the bounded design model.
- If the TypeScript checker fails only after a scratch edit, that is the mutation proof working. Revert the scratch edit.

Do not change product code to silence a finding unless the user asked for a fix.

## Update the sync commit

After a verified change to covered code:

1. Diff the coverage map from the sync commit above to `HEAD`.
2. If a covered function changed shape, update the matching TLA+ action or the TypeScript checker so each still points at code a reviewer can open. Keep one indivisible engine `apply` as one step.
3. Rerun `./scripts/verify-formal.sh`.
4. Prove the check can still fail: make a scratch break in the real code (for example comment out the `mustCoup` guard in `applyAction`), confirm `./scripts/verify-formal.sh` exits non-zero, then revert the scratch break and confirm the script exits 0.
5. Set the sync commit in this file to the commit you checked. Move it only after that confirmation.

If covered code changed and this skill was not rerun, use `/maintain-formal-verification-skill`.

## Bounds and assumptions

- TLA+ race model: 3 seats, at most 4 submitted commands, queue length 2, 2 command ids.
- TLA+ must-Coup model: coins 0..12, one attempted action.
- TLA+ assassination model: target starts with 1 or 2 influence; actor may or may not hold Assassin.
- TLA+ card model: 3 players, 15 cards as counts, 8 steps.
- TLA+ hidden-info model: 2 seats, 2 hidden cards each, 2-card deck, opponent Exchange.
- Live checker: 3-player setups, bounded BFS of legal moves, exhaustive command agreement with `legalMoves`, plus one real server race with concurrent challenges.

Out of scope: Reformation, Inquisitor, timers as a liveness proof, UI rendering, and unbounded 6-player state space. See `formal/FORMAL_VERIFICATION_GUIDE.md`.
