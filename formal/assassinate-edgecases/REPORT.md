# Assassinate / Contessa edge-case verification

This suite formally checks the Coup Assassinate, Contessa block, challenge, and lose-influence rules against the real engine in `packages/coup-engine`.

The model is transcribed from:

- `packages/coup-engine/src/apply.ts` (`loseInfluence`, `openBlockOrResolve`, `resolveAction`, `refundAssassinate`, `applyConcede`, `applyProve`, `applyPass`)
- `docs/COUP_RULES_SPEC.md` assassination timing and double-loss notes

Players in the formal models are `A` (assassin actor), `T`/`B` (target), and `C` (third party).

## Engine inspection

Relevant engine behavior:

1. Assassinate deducts 3 coins immediately, then opens an Assassin challenge window.
2. A failed Assassin claim refunds the 3 coins and cancels the action.
3. A standing Assassin claim opens a Contessa block window for a living target.
4. A standing Contessa block ends the turn. The 3 coins stay spent.
5. A failed Contessa claim costs the target 1 influence, then the assassination resolves if the target is still alive.
6. `loseInfluence` auto-reveals a player's last influence. A player with 0 influences is skipped. A dead target is not asked to lose another influence.
7. If the target loses the Assassin challenge and still has influence, the Contessa window still opens.

## Required edge cases

| ID | Case | Real engine | TLC | Lean 4 |
| --- | --- | --- | --- | --- |
| EC1 | Target with 2 influences challenges Assassinate and loses: loses 1 for the failed challenge and 1 for Assassinate, never stuck | PASS | PASS | PASS |
| EC2 | Target with 1 influence challenges Assassinate and loses: eliminated immediately, no second `awaitLoseInfluence` prompt | PASS | PASS | PASS |
| EC3 | Third party challenges Assassinate and loses: third party loses 1, target still gets the Contessa window | PASS | PASS | PASS |
| EC4A | Target with 2 influences bluffs Contessa, Assassin challenges and wins: loses 1 for the bluff and 1 for Assassinate | PASS | PASS | PASS |
| EC4B | Target with 1 influence bluffs Contessa and loses: eliminated immediately, no second prompt | PASS | PASS | PASS |
| EC5A | Uncontested Contessa block: Assassin's 3 coins are not refunded | PASS | PASS | PASS |
| EC5B | Proven Contessa block: Assassin's 3 coins are not refunded | PASS | PASS | PASS |
| EC6 | Assassinate itself is successfully challenged: Assassin's 3 coins are refunded | PASS | PASS | PASS |

The real engine passed every listed case. No engine defect was found in these paths.

## TLA+ / TLC

`tla/AssassinateEdge.tla` models the paid Assassinate declaration through challenge, prove/concede, Contessa block, and lose-influence resolution.

- `Safety.cfg` exhaustively explores 16 initial configurations (target 1 or 2 influences, third party 1 or 2, actor holds Assassin or not, target holds Contessa or not). TLC found 422 distinct states and no invariant violation.
- Named configs `EC1` through `EC6` force each required script and check the terminal outcome.
- Safety invariants: type correctness, coin conservation, no lose-influence prompt for a player with 0 influences, no dead player in a pending window, eliminated players hold 0 coins, refund only after a failed Assassin claim, no refund after a standing Contessa block.

TLC mutants, which must fail:

| Mutant | Injected bug | Result |
| --- | --- | --- |
| `refundOnContessa` | Refund the fee when Contessa stands | Rejected |
| `deadPrompt` | Leave a 0-influence player in `awaitLoseInfluence` | Rejected |
| `skipSecondHit` | Skip the assassination hit after a failed Contessa challenge | Rejected |
| `noRefundOnChallenge` | Do not refund a successful Assassin challenge | Rejected |

## Lean 4

Lean 4.37.1 proofs live in `lean/`. Every edge-case theorem is closed by `decide`. There is no `sorry` and no custom `axiom`.

`#print axioms` reports only Lean standard axioms: `propext` and `Classical.choice`.

General lemmas:

- a 0-influence loss skips the prompt and runs the continuation
- a 1-influence loss auto-reveals, then runs the continuation
- a 2-influence loss opens `awaitLoseInfluence` for that player
- a dead target skips both the Contessa window and the assassination hit

## TypeScript conformance and mutation

`ts/conformance.ts` drives the eight cases through `@coup/engine` `apply()`. Result: 8/8 passed.

`ts/mutation.ts` copies the real engine, injects one bug at a time, and reruns the same cases. All five mutants were caught:

| Mutant | Bug | Caught by |
| --- | --- | --- |
| M1 | No refund after a successful Assassin challenge | EC6 |
| M2 | Refund when Contessa blocks | EC5A, EC5B |
| M3 | Prompt a dead player to lose influence | EC1, EC2, EC4A, EC4B |
| M4 | Skip the assassination hit after a failed Contessa challenge | EC4A |
| M5 | Skip the Contessa window after a third-party failed challenge | EC1, EC3 |

## How to run

```bash
bash formal/assassinate-edgecases/run.sh
```

The script downloads TLC 1.8.0, builds the engine, model-checks every config, builds the Lean proofs, audits axioms, runs the TypeScript conformance suite, and runs the mutation suite.

## Honest limits

- The TLA+ and Lean models cover the 3-player Assassinate resolution fragment, not a full 2-to-6 player Coup game.
- Card identities are abstracted to influence counts plus whether the actor holds Assassin and whether the target holds Contessa. Prove/redraw does not change influence count, matching the engine.
- Hidden information, Exchange, Steal, and unrelated actions are out of scope for this suite.
