# coup-wasm

Rust Coup rules engine compiled to WebAssembly. The browser client calls the same `legal_actions`, `validate_move`, `format_action_summary`, and `replay_step` functions that native tests run.

## Native checks

```bash
cargo test
cargo check --target wasm32-unknown-unknown
```

Or run `scripts/verify.sh`.

## WASM build

```bash
scripts/build-wasm.sh
```

The script writes `pkg/coup_wasm.js`, `pkg/coup_wasm.d.ts`, and `pkg/coup_wasm_bg.wasm`. Load them from TypeScript with `bindings/coup-wasm.ts`.

## JSON API

`create_game` takes `{ "playerIds": ["a","b"], "seed": 1 }`.

`legal_actions(stateJson, playerId)` accepts a full `GameState` or a `project_state` view. An empty `playerId` returns every legal `{ playerId, command }`.

`validate_move` returns `{ "ok": true }` or `{ "ok": false, "error": { "code", "message" } }`.

`replay_step` applies one command to a full state. The state stores `rngState`, so the same seed and command log always produce the same result.

`project_state` hides other players' face-down cards, the court deck, and exchange draws the viewer does not own.
