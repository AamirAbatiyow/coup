#!/usr/bin/env bash
# Build the Lean 4 conservation package, print axioms, and run the mutation test.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")" && pwd)"
cd "$ROOT"

if [[ -x "${HOME}/.elan/bin/elan" ]]; then
  export PATH="${HOME}/.elan/bin:${PATH}"
fi

if ! command -v lake >/dev/null 2>&1; then
  echo "lake not found; install Lean via elan first" >&2
  exit 1
fi

echo "=== Forbidden tokens ==="
if grep -R --include='*.lean' -nE '\b(sorry|admit|native_decide)\b' \
    CoupConservation CoupConservation.lean PrintAxioms.lean; then
  echo "ERROR: found sorry, admit, or native_decide in the proof library" >&2
  exit 1
fi
if grep -R --include='*.lean' -nE '^[[:space:]]*axiom\b' \
    CoupConservation CoupConservation.lean PrintAxioms.lean; then
  echo "ERROR: found a custom axiom in the proof library" >&2
  exit 1
fi
echo "No sorry / admit / native_decide / custom axiom tokens"

echo "=== lake build ==="
lake build

echo "=== #print axioms ==="
AXIOM_OUT="$(mktemp)"
lake env lean PrintAxioms.lean | tee "$AXIOM_OUT"

if grep -q "sorryAx" "$AXIOM_OUT"; then
  echo "ERROR: a theorem depends on sorryAx" >&2
  exit 1
fi

# Custom axioms would appear as names other than Lean's standard three.
if grep -E "depends on axioms:" "$AXIOM_OUT" | grep -Ev "propext|Classical.choice|Quot.sound|depends on axioms: \[\]"; then
  # Allow the standard Lean axioms only.
  UNEXPECTED="$(grep -E "depends on axioms:" "$AXIOM_OUT" | sed -E 's/.*depends on axioms: \[([^]]*)\].*/\1/' | tr ',' '\n' | sed 's/^[[:space:]]*//;s/[[:space:]]*$//' | grep -Ev '^(propext|Classical.choice|Quot.sound)?$' || true)"
  if [[ -n "${UNEXPECTED}" ]]; then
    echo "ERROR: unexpected axioms: ${UNEXPECTED}" >&2
    exit 1
  fi
fi

echo "=== mutation proof ==="
bash test/mutation.sh

echo "=== lake build (clean exit) ==="
lake build
echo "Lean conservation package: OK"
