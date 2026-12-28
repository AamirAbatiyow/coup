#!/usr/bin/env bash
# Confirm a deliberately broken reveal cannot be proved card-conserving.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

export PATH="${HOME}/.elan/bin:${PATH}"

echo "Mutation proof: compiling mutation/BrokenReveal.lean (expected to fail)"
set +e
OUTPUT="$(lake env lean mutation/BrokenReveal.lean 2>&1)"
STATUS=$?
set -e

echo "$OUTPUT"

if [[ "$STATUS" -eq 0 ]]; then
  echo "ERROR: broken reveal unexpectedly compiled; mutation proof failed"
  exit 1
fi

if ! grep -Eq "error|unsolved goals|type mismatch" <<<"$OUTPUT"; then
  echo "ERROR: broken reveal failed without a Lean proof/type error"
  exit 1
fi

echo "Mutation proof: broken reveal failed to typecheck/prove, as required"
