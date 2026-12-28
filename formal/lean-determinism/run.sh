#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")" && pwd)"
REPO="$(cd "$ROOT/../.." && pwd)"
cd "$ROOT"

if [[ -f "$HOME/.elan/bin/elan" ]]; then
  export PATH="$HOME/.elan/bin:$PATH"
fi

if ! command -v lake >/dev/null 2>&1; then
  echo "lake is required. Install Lean 4 with elan." >&2
  exit 1
fi

echo "==> Building Lean package"
lake build CoupDeterminism
lake build diffcheck

echo "==> Scanning for forbidden proof escapes"
if grep -R --include='*.lean' -nE '(^|[^[:alnum:]_])(sorry|admit|native_decide)([^[:alnum:]_]|$)' \
    CoupDeterminism CoupDeterminism.lean PrintAxioms.lean DiffCheck.lean; then
  echo "forbidden tactic found" >&2
  exit 1
fi
if grep -R --include='*.lean' -nE '^[[:space:]]*axiom[[:space:]]' \
    CoupDeterminism CoupDeterminism.lean PrintAxioms.lean DiffCheck.lean; then
  echo "custom axiom found" >&2
  exit 1
fi

echo "==> Printing axioms"
AXIOM_OUT="$(mktemp)"
lake env lean PrintAxioms.lean | tee "$AXIOM_OUT"
if grep -E "sorryAx|ofReduceBool|Lean.ofReduceBool|axiom " "$AXIOM_OUT"; then
  echo "unexpected axiom or sorryAx in #print axioms" >&2
  exit 1
fi

echo "==> Mutation: broken non-idempotent reducer must fail to prove"
if lake env lean MutationBroken.lean; then
  echo "mutation unexpectedly proved duplicate_command_idempotent" >&2
  exit 1
fi
echo "mutation proof failed as required"

echo "==> Mutation counterexample must compile"
lake env lean MutationCounterexample.lean

echo "==> TypeScript differential trace against the real reducer"
mkdir -p differential/out
(
  cd "$REPO"
  npx tsx formal/lean-determinism/differential/generate.ts
)
lake exe diffcheck differential/out/trace.jsonl

echo "LEAN DETERMINISM PASS"
