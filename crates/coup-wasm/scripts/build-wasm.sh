#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

if ! rustup target list --installed | grep -qx 'wasm32-unknown-unknown'; then
  rustup target add wasm32-unknown-unknown
fi

if ! command -v wasm-bindgen >/dev/null 2>&1; then
  cargo install wasm-bindgen-cli --version 0.2.100 --locked
fi

TARGET="${WASM_BINDGEN_TARGET:-web}"
OUT_DIR="${WASM_OUT_DIR:-$ROOT/pkg}"

cargo build --release --target wasm32-unknown-unknown
WASM_FILE="$ROOT/target/wasm32-unknown-unknown/release/coup_wasm.wasm"
if [ ! -f "$WASM_FILE" ]; then
  WASM_FILE="$ROOT/../../target/wasm32-unknown-unknown/release/coup_wasm.wasm"
fi
wasm-bindgen \
  --target "$TARGET" \
  --out-dir "$OUT_DIR" \
  "$WASM_FILE"

echo "wrote $OUT_DIR"
