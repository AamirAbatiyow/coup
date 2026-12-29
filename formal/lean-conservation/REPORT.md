# Lean 4 conservation report

Machine-checked proofs for Coup's card economy, role multiset, coins, and live influences.

Package: `formal/lean-conservation/`  
Toolchain: `leanprover/lean4:v4.37.1`  
Library: core Lean only (no Mathlib)

Run:

```bash
./scripts/verify-formal.sh
```

The unified gate builds the Lake package, prints `#print axioms`, compiles the mutation file (expected failure), and greps for `sorry`, `admit`, and `native_decide`.

## Required theorems

| Theorem | Statement |
| --- | --- |
| `card_count_preserved` | Every reachable state of a 2–6 player game, after any number of turns, has `hands + revealed + deck = 15`. Hands include live influences and pending Ambassador Exchange draws, matching `collectAllCards`. |
| `role_multiset_preserved` | Every reachable state has exactly 3 copies of each role. |
| `coins_nonneg_preserved` | Every reachable state has non-negative player coins and treasury. Coins are modelled as `Int`, so underflow is a real obligation. |
| `alive_influence_monotone` | Across any legal step from a reachable state, total unrevealed influences never increase. |

Supporting reachable/step theorems:

- `reachable_invariants`
- `role_multiset_preserved_step`
- `step_allCards_perm`
- `step_card_count`
- `step_role_multiset`
- `step_coins_nonneg`
- `step_live_le`
- `step_player_count`

## `#print axioms`

Captured from `lake env lean PrintAxioms.lean` on Lean 4.37.1:

```
'Coup.card_count_preserved' depends on axioms: [propext, Classical.choice, Quot.sound]
'Coup.role_multiset_preserved' depends on axioms: [propext, Classical.choice, Quot.sound]
'Coup.coins_nonneg_preserved' depends on axioms: [propext, Classical.choice, Quot.sound]
'Coup.alive_influence_monotone' depends on axioms: [propext, Classical.choice, Quot.sound]
'Coup.role_multiset_preserved_step' depends on axioms: [propext, Classical.choice, Quot.sound]
'Coup.reachable_invariants' depends on axioms: [propext, Classical.choice, Quot.sound]
'Coup.step_allCards_perm' depends on axioms: [propext, Classical.choice]
'Coup.step_coins_nonneg' depends on axioms: [propext, Classical.choice, Quot.sound]
'Coup.step_live_le' depends on axioms: [propext, Classical.choice, Quot.sound]
```

These three names are Lean's standard axioms. The library declares no custom axioms. The sources contain no `sorry`, `admit`, or `native_decide`. The unified gate greps for those tokens and for `sorryAx`.

## Mapping to the repository

| Lean declaration | Repository source |
| --- | --- |
| `Role`, `standardDeck`, `copiesPerRole`, `cardCount` | `packages/coup-engine/src/types.ts`, `packages/coup-engine/src/cards.ts` |
| `Player`, `Phase`, `GameState`, `pendingCards`, `allCards` | `packages/coup-engine/src/types.ts`, `packages/coup-engine/src/query.ts` (`collectAllCards`, `pendingExchangeCards`) |
| `dealGame`, `Initial`, `startingCoins` | `packages/coup-engine/src/createGame.ts` (`createGame`) |
| `applyTake` | `takeTreasury` + `addCoins` in `apply.ts` (Income, Foreign Aid, Tax) |
| `applyPay` | `payToTreasury` in `apply.ts` (Coup 7, Assassinate 3) |
| `applySteal` | `resolveAction` steal branch in `apply.ts` |
| `applyRefund` | `refundAssassinate` in `apply.ts` |
| `applyReveal`, `revealPlayer` | `revealInfluence` + `eliminateIfDead` in `apply.ts` |
| `applyProveReplace` | `proveClaim` in `apply.ts` (return card, shuffle, draw replacement) |
| `applyExchangeDraw` | Exchange resolve in `resolveAction` (`drawCards(deck, 2)`) |
| `applyExchangeReturn` | `applyReturnCards` in `apply.ts` |
| `endTurn` | `endTurn` in `apply.ts` |
| `Step.phaseOnly` | pass / challenge / block / window updates that do not move cards or coins |
| `Reachable` | any finite sequence of legal engine updates from `createGame` |
| `cardCountOK`, `roleMultisetOK`, `coinsNonneg` | `packages/coup-engine/src/invariants.ts` |

Player identities in the engine are unique strings. The Lean model uses seat indices `0 .. n-1`, which is isomorphic because ids are unique and stable.

Shuffle is modelled as an arbitrary permutation (`List.Perm`). That is stronger than the engine's Fisher–Yates shuffle: every shuffle is a permutation, and conservation is proved for every permutation.

One engine `apply` call may compose several atomic Lean steps. Example: a successful prove runs `proveClaim`, then the challenger loses influence. Reachability is the inductive closure of the atomic steps, so every intermediate state is covered for any number of turns.

## Mutation proof

`mutation/BrokenReveal.lean` defines `brokenReveal`, which erases a live influence and does not add it to `revealed` or the deck. It then attempts `broken_reveal_preserves_card_count`.

`test/mutation.sh` compiles that file and requires a Lean error. On the current toolchain the failed goal includes a counterexample with total cards `≤ 14`. After that failure, `lake build` of the real library exits 0.

## Every theorem in the library

### `CoupConservation/Basic.lean`

- `standardDeck_length`
- `standardDeck_roleCount`
- `roleCount_perm`
- `length_perm`

### `CoupConservation/State.lean`

- `totalCards_eq_allCards_length`
- `packedPlayers_append`
- `packedPlayers_perm_split`
- `packedCards_perm_allCards`
- `influencesOf_append`
- `revealedOf_append`
- `influencesOf_length`
- `liveInfluenceCount_eq`

### `CoupConservation/Lemmas.lean`

- `perm_eraseIdx_getElem`
- `perm_eraseIdx_card`
- `packedPlayers_set`
- `packedPlayers_split`
- `influencesOf_set`
- `revealedOf_set`
- `influencesOf_split`
- `revealedOf_split`
- `getElem?_eq_getElem'`
- `length_set_eq`
- `mem_set_cases`
- `coins_nonneg_set`
- `sum_set_le`
- `sum_set_eq`
- `live_sum_set_le`
- `live_sum_set_eq`
- `min_nonneg_of_nonneg`
- `take_min_bounds`
- `treasury_after_take`
- `dealHands_perm`
- `dealHands_length_hands`
- `dealHands_hand_length`
- `startingCoins_nonneg`
- `mkPlayersFrom_length`
- `mkPlayers_length`
- `mkPlayersFrom_coins_nonneg`
- `mkPlayers_coins_nonneg`
- `revealedOf_mkPlayersFrom`
- `mkPlayers_revealed_nil`
- `influencesOf_mkPlayersFrom`
- `influencesOf_mkPlayers`
- `paidCoinsFrom_nonneg`
- `paidCoins_nonneg`
- `mkPlayersFrom_coins_sum`
- `mkPlayers_coins_sum`
- `allCards_set_players`
- `allCards_split_player`

### `CoupConservation/Setup.lean`

- `two_mul_le_fifteen`
- `initial_player_count`
- `initial_allCards_perm`
- `initial_card_count`
- `initial_role_multiset`
- `initial_coins_nonneg`
- `initial_live_influences`

### `CoupConservation/Transitions.lean`

- `endTurn_players`
- `endTurn_deck`
- `endTurn_treasury`
- `endTurn_pending`
- `endTurn_allCards`
- `endTurn_live`
- `endTurn_coins`
- `get_of_getElem?`

### `CoupConservation/Proofs.lean`

- `packedCards_perm_allCards_symm`
- `packedPlayers_set_cards`
- `packedCards_set_cards`
- `packedCards_same_players_deck_pending`
- `perm_reveal_player`
- `length_set_players`
- `perm_replace_block`
- `packedCards_applyTake`
- `packedCards_applyPay`
- `packedCards_applyRefund`
- `packedCards_applySteal`
- `packedCards_reveal_perm`
- `packedCards_prove_perm`
- `packedCards_exchangeDraw_perm`
- `packedCards_exchangeReturn_perm`
- `packedCards_endTurn`
- `step_packed_perm`
- `step_allCards_perm`
- `step_card_count`
- `step_role_multiset`
- `step_player_count`
- `coins_nonneg_set_player`
- `coins_applyTake`
- `coins_applyPay`
- `coins_applyRefund`
- `min_two_coins_bounds`
- `coins_applySteal`
- `coins_set_same_coins`
- `coins_applyReveal`
- `step_coins_nonneg`
- `live_set_le`
- `live_set_eq`
- `reveal_length_le`
- `prove_length_eq`
- `live_eq_of_players`
- `live_coins_only`
- `step_live_le`
- `reachable_invariants`
- `card_count_preserved`
- `role_multiset_preserved`
- `coins_nonneg_preserved`
- `alive_influence_monotone`
- `role_multiset_preserved_step`

### Mutation file (must not compile)

- `broken_reveal_preserves_card_count`
