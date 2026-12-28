#!/usr/bin/env bash
# Build the Lean package, audit axioms, run the mutation test, and check
# TypeScript conformance against the real Coup projection.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")" && pwd)"
REPO="$(cd "$ROOT/../.." && pwd)"
cd "$ROOT"

if [[ -f "$HOME/.elan/bin/elan" ]]; then
  export PATH="$HOME/.elan/bin:$PATH"
fi

if ! command -v lake >/dev/null 2>&1; then
  echo "Lean/Lake not found; installing elan..."
  curl https://raw.githubusercontent.com/leanprover/elan/master/elan-init.sh -sSf | sh -s -- -y --default-toolchain none
  export PATH="$HOME/.elan/bin:$PATH"
fi

echo "== Lean toolchain =="
lean --version
lake --version

echo "== Build proofs =="
lake build

echo "== Axiom audit =="
bash "$ROOT/scripts/check-axioms.sh"

echo "== Mutation test =="
bash "$ROOT/scripts/mutation.sh"

echo "== TypeScript conformance =="
if [[ ! -d "$REPO/node_modules" ]]; then
  (cd "$REPO" && npm ci)
fi
(cd "$REPO" && npm run build -w @coup/engine)
npx tsx "$ROOT/scripts/conformance.ts"

echo "FV07 PASS"
