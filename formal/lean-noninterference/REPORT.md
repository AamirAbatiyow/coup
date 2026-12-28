# FV07: Lean 4 machine-checked information-flow non-interference

This package proves that Coup's client-state projection leaks no hidden cards.
The model follows `packages/coup-engine/src/project.ts` for seated players and
`src/shared/snapshot.ts` for spectators.

## How to run

```bash
# from the repository root, after Node deps are installed
bash formal/lean-noninterference/run.sh
```

`run.sh` builds the Lake package, audits axioms, runs the mutation test, and
checks TypeScript/Lean conformance.

## Model

| Lean | Repository |
| --- | --- |
| `GameState` | `packages/coup-engine/src/types.ts` `GameState` |
| `Viewer.Player seat` | seated `PlayerId` passed to `projectStateForPlayer` |
| `Viewer.Spectator` | spectator path in `buildSnapshot` |
| `project s v` | player: `projectStateForPlayer`; spectator: all face-down cards and Exchange draws hidden |
| `ClientView` | `ProjectedState` |

Hidden information in the engine is:

- every player's face-down `influences`
- Court `deck` order and contents
- Ambassador `awaitExchange.drawn` cards

Public information is coins, revealed cards, influence counts, deck count,
treasury, bank, actor, turn, and every non-exchange phase field. Exchange
phases publish the actor and `drawnCount` only.

`SecretIndistinguishable v s1 s2` holds when `s1` and `s2` agree on those
public fields and on `v`'s own hidden cards. For a seated player that means
the viewer's face-down influences, plus the Exchange buffer when the viewer
is the exchanging actor. A spectator has no private cards.

## Theorems

All three required theorems compiled with Lean 4.37.1.

1. `projection_noninterference`  
   If `SecretIndistinguishable v s1 s2`, then `project s1 v = project s2 v`.

2. `spectator_zero_secrets`  
   If `PublicAgree s1 s2`, then `project s1 .Spectator = project s2 .Spectator`.

3. `deck_permutation_invariance`  
   If the phase is not `awaitExchange` and `deck'` is a permutation of the
   Court deck, then every viewer's projection is unchanged.

A stronger lemma, `deck_permutation_invariance_all_phases`, drops the
Exchange restriction. Projection reads only `deck.length`, so remaining
Court-deck order never affects a client view, including during Exchange.
Drawn Exchange cards are stored on the phase, not in the deck.

## Axiom audit

`#print axioms` on the required theorems:

```
'Coup.projection_noninterference' depends on axioms: [propext, Classical.choice, Quot.sound]
'Coup.spectator_zero_secrets' depends on axioms: [propext, Classical.choice, Quot.sound]
'Coup.deck_permutation_invariance' depends on axioms: [propext, Classical.choice, Quot.sound]
```

Those three names are Lean's standard logical axioms. The audit script
rejects `sorryAx`, compiler-trust axioms, and any other name. The Lean
sources contain no admitted goals, no compiler-trusted evaluation, and no
custom `axiom` declarations.

## Mutation test

Two checks show that leaking one opponent card is enough to break the claim.

1. `mutation_breaks_noninterference` builds two states that are
   `SecretIndistinguishable` for seat A and differ only in B's face-down
   cards. Honest `project` returns the same view. `projectLeak`, which
   reveals each opponent's first influence, returns different views.

2. `scripts/mutation.sh` patches `projectPlayer` so a non-owner sees the
   first opponent card face-up. `lake build CoupNoninterference.Theorems`
   then fails: `projectPlayer_eq_of_public` can no longer close the
   non-owner case from public lengths alone. The script restores the
   honest projector and rebuilds.

## TypeScript conformance

`scripts/conformance.ts` serializes real engine states, asks the Lean
executable for `project`, and compares the result with:

- `projectStateForPlayer` for every seat
- the spectator projection used by the table snapshot path

The fixture set includes 2- to 6-player deals, a live Exchange, random
legal play, Court-deck permutations, and opponent-secret swaps. Spectator
snapshots are also scanned for hidden card ids.

Local run: `CONFORMANCE PASS: 498 Lean/repo projections across 42 states`.

## Scope

This package verifies the projection function. It does not re-prove the
full Coup transition system. Engine invariants, command legality, and
server snapshot leak scans remain in the existing TypeScript tests.
