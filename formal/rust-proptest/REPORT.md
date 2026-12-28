# FV13 report: Rust Proptest stateful differential verification

## Verdict

The pure-Rust Coup engine matches the independent reference specification on
**100,000** generated command sequences. Proptest killed **5/5** injected
engine mutants with shrunk counterexamples, then the clean engine passed
again.

## What was verified

Two independently written models share only the observational vocabulary in
`coup-obs`:

| Model | Crate | Role |
| --- | --- | --- |
| Reference specification | `coup-spec` | Declarative transition relation δ(s, p, c) over named predicates |
| Engine under test | `coup-engine` | Fast state machine mirroring `packages/coup-engine` |

`coup-spec` does not depend on `coup-engine`.

At every step the checker requires:

- identical accept / reject decisions and error codes
- identical full game state, including Court deck order
- identical RNG cursor after shuffles
- identical legal-move sets
- card-partition, coin-accounting, deadlock, and winner invariants
- hidden-information projections that never serialize another player's
  face-down cards, Court contents, or Exchange draws

Rejected commands must leave state and RNG unchanged.

## Campaign

Command: `./target/release/verify --cases 100000`

| Quantity | Result |
| --- | --- |
| Sequences | 100,000 (40,000 legal + 60,000 mixed/adversarial) |
| Transitions | 2,983,566 |
| Accepted commands | 2,032,574 |
| Rejected commands | 950,992 |
| Finished games | 25,857 |
| Elapsed | 555.8 s |

Player-count coverage:

| Players | Sequences |
| --- | --- |
| 2 | 20,009 |
| 3 | 19,986 |
| 4 | 19,776 |
| 5 | 20,124 |
| 6 | 20,105 |

Action and response coverage:

| Event | Count |
| --- | --- |
| Income | 85,404 |
| Foreign Aid | 85,142 |
| Coup | 1,038 |
| Tax | 85,166 |
| Assassinate | 21,793 |
| Steal | 189,284 |
| Exchange declared | 85,531 |
| Exchange returns | 28,451 |
| Challenges | 351,145 |
| Blocks | 95,542 |
| Assassination double-loss windows | 7,986 |

Mixed sequences include invalid and adversarial commands: wrong actor,
unknown player, self-target, illegal block roles, out-of-range influence
indexes, duplicate Exchange returns, and commands issued in the wrong phase.

`proptest-state-machine` generates state-dependent transitions and shrinks
failures to a minimal `(setup, command sequence)` counterexample.

## Mutation proof

`./mutation_test.sh` compiles the engine with one real semantic bug at a
time. Each mutant is a behavioral change in `coup-engine`, detected by the
same differential / invariant checker.

| Mutant | Injected bug | Result | Shrunk witness |
| --- | --- | --- | --- |
| `mutant-card-leak` | Projection reveals every face-down influence and Exchange draw | Killed | 2 players, seed 0, start 0 |
| `mutant-coin-underflow` | Skip Coup/Assassinate cost checks; Steal always takes 2 with wrapping subtraction | Killed | 4 players, seed 0, start 2; engine accepted Coup with fewer than 7 coins |
| `mutant-skip-must-coup` | Allow non-Coup actions at 10 or more coins | Killed | 2 players, seed 0, start 0; Income accepted at 10 coins |
| `mutant-contessa-refund` | Refund the 3-coin assassination fee when a Contessa block stands | Killed | 2 players, seed 0, start 0; actor coins 4 vs spec 1 after the block |
| `mutant-wrong-turn` | Advance two seats instead of the next living player | Killed | 2 players, seed 0, start 0; actor P2 vs spec P1 after Income |

Killed: **5/5**. After restoring the clean engine, hunters, scenarios,
stateful smoke tests, and 2,000 differential sequences all passed.

## How to reproduce

```bash
cd formal/rust-proptest
./run.sh
```

`run.sh` runs workspace tests, the 100,000-sequence campaign, and the
mutation proof. CI runs the same script in
`.github/workflows/formal-rust-proptest.yml`.

## Scope notes

- Base Coup only, 2 to 6 players, matching `docs/COUP_RULES_SPEC.md`.
- Court shuffles use the same mulberry32 Fisher–Yates oracle as the
  TypeScript engine so traces can compare deck order. The published rules
  require a shuffle; they do not name an algorithm.
- This suite verifies the Rust models. It does not re-execute the
  TypeScript package on every generated sequence.
