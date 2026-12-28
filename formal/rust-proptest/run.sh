#!/usr/bin/env bash
# Full FV13 run: unit tests, 100k+ stateful differential sequences, mutation proof.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")" && pwd)"
cd "$ROOT"

CASES="${FV_CASES:-100000}"
if [[ "$CASES" -lt 100000 ]]; then
  echo "FV_CASES must be at least 100000 (got ${CASES})"
  exit 1
fi

echo "==> rustc $(rustc --version)"
echo "==> cargo test --workspace --release"
cargo test --workspace --release

echo "==> differential verification: ${CASES} sequences"
cargo build --release -p coup-verify --bin verify
./target/release/verify --cases "$CASES" | tee "${ROOT}/target/verify-report.json"

echo "==> mutation proof"
chmod +x "${ROOT}/mutation_test.sh"
"${ROOT}/mutation_test.sh"

echo
echo "FV13 complete"
