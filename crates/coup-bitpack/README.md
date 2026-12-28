# coup-bitpack

Zero-allocation bitpacked Coup engine for 2-6 players. Built for bot rollouts and fuzzing.

## Explain the Number

Measured on this workspace VM: Intel Xeon, 4 vCPU, `rustc 1.83.0`, `--release` with LTO and `codegen-units = 1`. Single-threaded.

| Quantity | Value | How it was measured |
| --- | --- | --- |
| Packed size | **48 bytes** | `size_of::<PackedState>()`. 6 × `u64` words. Under the 128-byte cap. |
| Packed bits used | **298** | 6 seats × 18 bits, court, exchange, control fields, 64-bit RNG. |
| Unpacked `Work` | **80 bytes** | Stack mutation form. Still under 128 bytes. |
| Transition allocation | **0** | Counting allocator around 2,000 packed `apply` calls plus a 6-player fast rollout. |
| Fast rollouts | **197,168 games/sec** | 200,000 random legal-move games, unpacked fast path, 1.014 s. |
| Fast transitions | **7,227,881 /sec** | 7,331,691 transitions inside those 200,000 games. |
| Packed API transitions | **550,751 /sec** | 5,000,000 `PackedState::apply` calls, including unpack/pack, 9.079 s. |
| Verified games | **1,000,000 / 1,000,000 wins** | Packed public API, invariants after every transition, 36,627,102 transitions, 88.053 s. |

Reproduce:

```bash
cargo test -p coup-bitpack --release
cargo run -p coup-bitpack --release --bin coup-bitpack-bench -- 200000 5000000
cargo run -p coup-bitpack --release --bin coup-bitpack-verify -- 1000000
```

The verify binary is slower than the bench because it unpacks, checks invariants, and plays through the packed API after every transition.

## Prove It Works

Rules follow the published 2-6 player Coup contract: two-player starting coins, mandatory Coup at 10, assassination payment and refund, challenge-before-block, prove/concede, Exchange, and elimination coin return.

Invariants after every transition:

- 15 cards, 3 of each role
- live + revealed cards per seat = 2
- coins + treasury = bank
- non-terminal states have a legal move
- terminal states have exactly one living winner

The 1,000,000-game run cycles player counts 2 through 6, 200,000 games each, and exits non-zero on any invariant failure or unfinished game.

## API

```rust
use coup_bitpack::{Move, PackedState};

let mut state = PackedState::new_game(4, 1).unwrap();
let mv = state.legal_moves().as_slice()[0];
state = state.apply(mv).unwrap();
```

`legal_moves` returns a stack `MoveList`. `apply` takes `self` by value because the state is `Copy`.
