# Lean 4 certified event-sourced reducer

This package machine-checks determinism, replay equivalence, and `commandId`
idempotency for Coup's event-sourced command reducer.

The Lean model follows the live TypeScript sources:

- `packages/coup-engine/src/apply.ts` (`apply`)
- `packages/coup-engine/src/createGame.ts` (`createGame`)
- `packages/coup-engine/src/rng.ts` (mulberry32)
- `packages/coup-engine/src/eventReducer.ts` (`seed`, `applyCommand`, `replayLog`)

PRNG state is explicit. The certified reducer state is:

```
{ seed, playerIds, game, rng, seen commandIds, event log }
```

## Theorems

| Theorem | Statement |
| --- | --- |
| `reducer_deterministic` | Same state and same envelope produce the same next state and the same emitted events. |
| `replay_equivalence` | Replaying the recorded event log from the initial seed reproduces the live final reducer state. |
| `replay_equivalence_bit_for_bit` | The canonical encodings of the replayed state and the live state are identical. |
| `duplicate_command_idempotent` | An already-seen `commandId` leaves the reducer state completely unchanged and emits no events. |
| `rejected_command_preserves_state` | An invalid command leaves game, RNG, seen-set, and log unchanged, and does not consume the `commandId`. |

Rejected commands do not enter the seen-set. A later retry with the same
`commandId` is therefore not treated as a duplicate. The live WebSocket server
still records rejected ids in `room.processed` so a retry of the same rejected
payload returns the same error; that transport cache sits above this reducer.

## `#print axioms`

```
'Coup.reducer_deterministic' depends on axioms: [propext, Classical.choice, Quot.sound]
'Coup.apply_deterministic' depends on axioms: [propext, Classical.choice, Quot.sound]
'Coup.duplicate_command_idempotent' depends on axioms: [propext, Classical.choice, Quot.sound]
'Coup.rejected_command_preserves_state' depends on axioms: [propext, Classical.choice, Quot.sound]
'Coup.replay_equivalence' depends on axioms: [propext, Classical.choice, Quot.sound]
'Coup.replay_equivalence_bit_for_bit' depends on axioms: [propext, Classical.choice, Quot.sound]
'Coup.replay_run_suffix' depends on axioms: [propext, Classical.choice, Quot.sound]
```

These are Lean's three standard axioms. The package introduces no custom
axioms. The sources contain no `sorry`, `admit`, or `native_decide`.

## Mutation check

`MutationBroken.lean` deletes the seen-set guard and then states the same
idempotency theorem. `run.sh` requires that file to fail to compile.

`MutationCounterexample.lean` kernel-checks a concrete witness: after a full
round of Income, re-applying the original `commandId` with the broken reducer
raises P1 from 3 coins to 4 coins.

## Differential test

`differential/generate.ts` drives the real TypeScript reducer through seeded
games, injecting illegal commands and duplicate `commandId`s. It writes
canonical snapshots of game state, wrapped mulberry32 counter, seen-set, and
log. `diffcheck` replays the same envelopes in Lean and requires bit-for-bit
equality, then checks `replayLog` against the live final state.

## Run

```bash
bash formal/lean-determinism/run.sh
```
