#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")" && pwd)"
cd "$ROOT"

if ! command -v cargo >/dev/null 2>&1; then
  echo "Rust is required. Install from https://rustup.rs" >&2
  exit 1
fi

echo "== toolchain =="
rustc --version
cargo --version

echo "== cargo test --release =="
cargo test --release -- --nocapture

echo "== exhaustive checker report =="
cargo run --release --bin check -- all
cargo run --release --bin probe -- all
