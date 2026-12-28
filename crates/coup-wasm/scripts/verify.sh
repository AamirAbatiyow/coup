#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

cargo test
cargo check --target wasm32-unknown-unknown

if ! command -v wasm-bindgen >/dev/null 2>&1; then
  cargo install wasm-bindgen-cli --version 0.2.100 --locked
fi

"$ROOT/scripts/build-wasm.sh"
test -f "$ROOT/pkg/coup_wasm.js"
test -f "$ROOT/pkg/coup_wasm.d.ts"
test -f "$ROOT/pkg/coup_wasm_bg.wasm"

WASM_BINDGEN_TARGET=nodejs WASM_OUT_DIR="$ROOT/pkg-node" "$ROOT/scripts/build-wasm.sh"
node "$ROOT/scripts/smoke-node.mjs"
