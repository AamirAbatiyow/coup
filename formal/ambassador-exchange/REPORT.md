# Ambassador Exchange formal verification report

FV17 verifies Coup's Ambassador Exchange: draw 2 from the Court deck, choose 2 cards to return, shuffle those cards back into the deck.

## Implementation inspected

The live engine is `packages/coup-engine`.

| Step | Source | Behavior |
| --- | --- | --- |
| Draw | `apply.ts` `resolveAction` / `rng.ts` `drawCards` | If the Court deck has at least 2 cards, take the first 2. Those cards leave the deck and sit in `awaitExchange.drawn`. |
| Pool | `apply.ts` `applyReturnCards` | `pool = influences ++ drawn`. A 2-influence player holds 4 cards; a 1-influence player holds 3. |
| Return check | `applyReturnCards` | Two distinct card ids must both be found in the pool. `keep = pool.filter(id ≠ id1 ∧ id ≠ id2)` must have the same length as the current unrevealed influence count. |
| Shuffle back | `rng.ts` `shuffle` | Returned cards are appended to the remaining deck and Fisher–Yates shuffled (`i` from `n-1` down to `1`, swap with `j ∈ [0, i]`). |
| Reject | `apply` + `applyReturnCards` | Invalid returns yield `invalidReturnCards`. `apply` clones state first, so a rejection leaves the caller's state unchanged. |

Revealed cards are not part of the exchange pool and are never rewritten.

The engine identifies cards by unique `id`, not by pool index. The TypeScript suite treats unknown or foreign ids as the invalid-index cases: remaining-deck cards, other players' cards, revealed cards, duplicate ids, and unknown ids.

## Lean 4 model

`formal/ambassador-exchange` is a Lake project on Lean 4.37.1 with no Mathlib dependency.

- `AmbassadorExchange/Basic.lean` — cards `{ id, role }`, unique-id well-formedness, pool lookup and keep filter matching `applyReturnCards`.
- `AmbassadorExchange/Shuffle.lean` — Fisher–Yates over any finite seed sequence. Seeds are reduced modulo the current length, so every seed list is defined.
- `AmbassadorExchange/Exchange.lean` — draw 2, return 2, shuffle back.
- `AmbassadorExchange/Theorems.lean` — the required named theorems.
- `AmbassadorExchange/AxiomCheck.lean` — `#print axioms` for each required theorem.

Multiset equality is `List.Perm`. That relation is a bijection of positions that preserves every card, including duplicate roles with distinct ids.

## Theorems

All five required theorems compile with **no** `sorry`, **no** `native_decide`, and **no** custom axioms.

| Theorem | Statement |
| --- | --- |
| `exchange_preserves_multiset` | For a 1-influence or 2-influence hand, a successful exchange makes `hand_after ++ deck_after` a permutation of `hand_before ++ deck_before`. |
| `exchange_preserves_hand_size` | Unrevealed influence count is unchanged: 1 stays 1, 2 stays 2. Revealed cards are not inputs to Exchange and stay equal to themselves. |
| `exchange_preserves_deck_size` | Court deck length before Exchange equals Court deck length after the two returned cards are shuffled back. |
| `shuffle_is_permutation` | Fisher–Yates on any finite seed sequence preserves length and multiset. |
| `exchange_invalid_return_rejected` | Returning a card id that is neither held nor drawn is rejected and the exchange snapshot is unchanged. |

`#print axioms` reports only Lean's standard axioms: `propext`, `Classical.choice`, `Quot.sound`.

## Mutation test

`mutation/BuggyExchange.lean` widens the return check to `hand ++ drawn ++ remaining deck` and drops the keep-length guard. On a 1-influence counter-example it accepts a remaining-deck card, duplicates that card, and grows the hand from 1 to 2. The verified model rejects the same ids.

`mutation/run_mutation.sh` also patches `returnCards` in a temporary copy of the Lean model and rebuilds `exchange_preserves_multiset`. The mutant build must fail. A surviving proof would mean the suite does not actually depend on the return check.

## Z3 bounded checks

`z3/verify_exchange.py` re-checks the same properties on the finite sizes the engine uses:

- hand size 1 and 2
- Court deck length 2 through 11
- every legal pair of pool return indices
- rejection of indices outside the pool, including remaining-deck offsets
- Fisher–Yates permutations for lengths 0 through 7

Each query asks Z3 for a counter-example. `unsat` means the property holds on that bound.

## TypeScript conformance

`conformance/ambassador-exchange.conformance.ts` drives the real `@coup/engine`:

- every legal return for a 2-card hand
- every legal return for a 1-card hand
- duplicate roles in hand and draw
- invalid ids / invalid indices, with a JSON snapshot proving state is unchanged
- foreign cards: other player, revealed, remaining deck
- wrong player and wrong phase
- real `shuffle` preserves length and multiset across 200 seeds

## How to run

```bash
# Lean 4 via elan, plus Z3 and Node 20+
./formal/ambassador-exchange/run.sh
```

CI runs the same script from `.github/workflows/ambassador-exchange-fv.yml`.
