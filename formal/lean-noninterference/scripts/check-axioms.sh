#!/usr/bin/env bash
# Fail if required theorems use sorry, native_decide, or any custom axiom.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

FORBIDDEN_SRC=(sorry native_decide)
for token in "${FORBIDDEN_SRC[@]}"; do
  if grep -R --include='*.lean' -n "$token" . | grep -v '/.lake/' | grep -v 'REPORT.md'; then
    echo "forbidden token '$token' found in Lean sources" >&2
    exit 1
  fi
done

if grep -R --include='*.lean' -nE '^[[:space:]]*axiom[[:space:]]' . | grep -v '/.lake/'; then
  echo "custom axiom declaration found" >&2
  exit 1
fi

# Force the axiom audit module to re-elaborate so `#print axioms` is visible.
rm -f .lake/build/lib/lean/CoupNoninterference/Axioms.olean \
      .lake/build/lib/lean/CoupNoninterference/Axioms.ilean \
      .lake/build/ir/CoupNoninterference/Axioms.c \
      .lake/build/ir/CoupNoninterference/Axioms.setup.json
OUT="$(lake build CoupNoninterference 2>&1)"
echo "$OUT"

REQUIRED=(
  Coup.projection_noninterference
  Coup.spectator_zero_secrets
  Coup.deck_permutation_invariance
)

ALLOWED='propext Classical.choice Quot.sound'

for thm in "${REQUIRED[@]}"; do
  line="$(echo "$OUT" | grep "depends on axioms:" | grep "$thm" || true)"
  if [[ -z "$line" ]]; then
    # `#print axioms` is emitted as info during the Axioms module build.
    line="$(echo "$OUT" | grep "$thm" | grep "axioms" || true)"
  fi
  if [[ -z "$line" ]]; then
    echo "missing axiom report for $thm" >&2
    exit 1
  fi
  if echo "$line" | grep -Eq 'sorryAx|ofReduceBool|trustCompiler|Lean.ofReduceBool|Lean.trustCompiler'; then
    echo "$thm uses a forbidden axiom: $line" >&2
    exit 1
  fi
  axioms="$(echo "$line" | sed -n 's/.*depends on axioms: \[\(.*\)\]/\1/p')"
  IFS=',' read -r -a parts <<< "$axioms"
  for raw in "${parts[@]}"; do
    ax="$(echo "$raw" | xargs)"
    [[ -z "$ax" ]] && continue
    ok=0
    for allowed in $ALLOWED; do
      if [[ "$ax" == "$allowed" ]]; then
        ok=1
      fi
    done
    if [[ "$ok" -ne 1 ]]; then
      echo "$thm depends on custom/unexpected axiom '$ax'" >&2
      exit 1
    fi
  done
done

echo "AXIOM AUDIT PASS"
