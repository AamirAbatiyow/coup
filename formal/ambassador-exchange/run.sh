#!/usr/bin/env bash
# Ambassador Exchange formal verification suite.
# Lean 4 proofs + axiom audit + mutation test + Z3 bounded checks +
# TypeScript conformance against the real @coup/engine.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")" && pwd)"
REPO="$(cd "$ROOT/../.." && pwd)"
cd "$ROOT"

export PATH="${HOME}/.elan/bin:${PATH}"

fail() {
  echo "FAIL: $*" >&2
  exit 1
}

need() {
  command -v "$1" >/dev/null 2>&1 || fail "$1 is required"
}

need lake
need lean
need python3
need node
need npm

echo "== forbidden constructs =="
if grep -RInE --include='*.lean' '(^|[^[:alnum:]_])(sorry|native_decide)([^[:alnum:]_]|$)' \
    AmbassadorExchange AmbassadorExchange.lean mutation; then
  fail "found sorry or native_decide"
fi
if grep -RInE --include='*.lean' '^[[:space:]]*axiom[[:space:]]' \
    AmbassadorExchange AmbassadorExchange.lean mutation; then
  fail "found a custom axiom declaration"
fi
echo "no sorry, native_decide, or custom axiom declarations"

echo "== Lean build + axiom audit =="
AXIOM_LOG="$(mktemp)"
trap 'rm -f "$AXIOM_LOG"' EXIT
lake build | tee "$AXIOM_LOG"
if grep -E 'sorryAx|ofReduceBool|trustCompiler' "$AXIOM_LOG"; then
  fail "axiom audit found a forbidden axiom"
fi
python3 - "$AXIOM_LOG" << 'PY'
import re, sys
text = open(sys.argv[1]).read()
allowed = {"propext", "Classical.choice", "Quot.sound"}
lines = [ln for ln in text.splitlines() if "depends on axioms:" in ln]
if len(lines) < 5:
    raise SystemExit("expected #print axioms output for the required theorems")
required = [
    "shuffle_is_permutation",
    "exchange_preserves_multiset",
    "exchange_preserves_hand_size",
    "exchange_preserves_deck_size",
    "exchange_invalid_return_rejected",
]
for name in required:
    if not any(name in ln for ln in lines):
        raise SystemExit(f"missing axiom print for {name}")
for ln in lines:
    found = set(re.findall(r"[A-Za-z0-9_.]+", ln.split("depends on axioms:", 1)[1]))
    extra = found - allowed
    if extra:
        raise SystemExit(f"non-standard axioms in: {ln} extra={sorted(extra)}")
print("axiom audit: only propext, Classical.choice, Quot.sound")
PY

echo "== mutation test =="
bash mutation/run_mutation.sh

echo "== Z3 bounded checks =="
python3 -c 'import z3' 2>/dev/null || python3 -m pip install --user z3-solver
python3 z3/verify_exchange.py

echo "== TypeScript conformance against @coup/engine =="
(
  cd "$REPO"
  npm run build -w @coup/engine
  npx tsx --test formal/ambassador-exchange/conformance/ambassador-exchange.conformance.ts
)

echo "Ambassador Exchange formal verification suite passed"
