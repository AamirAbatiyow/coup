# coup-verify

Bounded formal state-space model checker for base Coup.

The crate contains a pure Rust Coup state machine, canonical state hashing, player projections, and a BFS/DFS explorer. Every reached state is checked for:

1. Card multiset conservation
2. Coin bounds and treasury accounting
3. Zero deadlocks (every non-terminal state has a legal move)
4. No hidden-information leak in player projections
5. Clean termination of every challenge/block/exchange chain

## Run

```bash
cargo test --release -- --nocapture
```

Release tests print exact unique-state counts, transition counts, and runtime. A representative `cargo test --release -- --nocapture` run reported:

```text
COUP_VERIFY label=reduced-deck-exhaustive unique_states=10933552 transitions=26607068 runtime_ms=44179 terminals=22540 max_depth=24 truncated=false failures=0
COUP_VERIFY label=adversarial-total unique_states=320004 transitions=489590 runtime_ms=968
```

The reduced-deck search uses two copies of each role, two players, and a 20-coin bank, and enumerates every deal. Chance draws are explicit moves, so deck order is not stored. Targeted subgraphs cover Assassinate double-loss, Contessa blocks, Ambassador Exchange, and 10-coin mandatory Coup.

```bash
cargo run --release -p coup-verify
```
