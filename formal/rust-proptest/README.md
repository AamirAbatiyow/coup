# Rust Proptest stateful differential verification (FV13)

This workspace verifies a pure-Rust Coup engine against an independent
reference specification.

## Layout

- `crates/coup-obs` — shared observational types, court-shuffle oracle, encodings
- `crates/coup-spec` — declarative reference model δ(s, p, c)
- `crates/coup-engine` — fast state machine mirroring `packages/coup-engine`
- `crates/coup-verify` — `proptest` + `proptest-state-machine` checker

The spec crate does not depend on the engine crate.

## Run

```bash
./run.sh
```

`run.sh` executes workspace tests, 100,000 stateful command sequences
(2–6 players, all seven actions, challenges, blocks, double-loss windows,
Ambassador exchanges, and adversarial commands), then the mutation proof.

```bash
./mutation_test.sh
```

injects five engine bugs, requires proptest to kill 5/5 with shrunk
counterexamples, and confirms the clean engine still passes.
