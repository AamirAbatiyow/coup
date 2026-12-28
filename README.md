# coup
Online multiplayer Coup card game

## Formal verification

`crates/coup-verify` is a bounded Rust model checker for base Coup. Run `cargo test --release -- --nocapture` to exhaust the reduced-deck state space and print unique states, transitions, and runtime.
