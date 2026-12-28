#!/usr/bin/env bash
# Flip resolution rules and require the package to stop compiling.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")" && pwd)"
cd "$ROOT"

if [[ -f "$HOME/.elan/env" ]]; then
  # shellcheck disable=SC1091
  source "$HOME/.elan/env"
fi

RULES="$ROOT/CoupResolution/Rules.lean"
BACKUP="$(mktemp)"
cp "$RULES" "$BACKUP"
restore() {
  cp "$BACKUP" "$RULES"
  rm -f "$BACKUP"
}
trap restore EXIT

mutate_and_expect_failure() {
  local label="$1"
  local from="$2"
  local to="$3"
  cp "$BACKUP" "$RULES"
  if ! grep -Fq "$from" "$RULES"; then
    echo "mutation source not found for $label: $from" >&2
    exit 1
  fi
  python3 - "$RULES" "$from" "$to" <<'PY'
import pathlib, sys
path = pathlib.Path(sys.argv[1])
text = path.read_text(encoding="utf-8")
old, new = sys.argv[2], sys.argv[3]
if old not in text:
    raise SystemExit(f"missing snippet: {old}")
path.write_text(text.replace(old, new, 1), encoding="utf-8")
PY
  if lake build CoupResolution.Theorems >/tmp/lean-mutation.log 2>&1; then
    echo "mutation unexpectedly compiled: $label" >&2
    cat /tmp/lean-mutation.log >&2
    exit 1
  fi
  echo "mutation rejected: $label"
}

mutate_and_expect_failure \
  "assassinate refund disabled" \
  "def refundAssassinateOnFailedActionClaim : Bool := true" \
  "def refundAssassinateOnFailedActionClaim : Bool := false"

mutate_and_expect_failure \
  "contessa block refunds assassinate" \
  "def refundAssassinateOnSuccessfulBlock : Bool := false" \
  "def refundAssassinateOnSuccessfulBlock : Bool := true"

mutate_and_expect_failure \
  "income becomes challengeable" \
  "def claimedRoleForAction : Action → Option Role
  | .income => none" \
  "def claimedRoleForAction : Action → Option Role
  | .income => some .duke"

mutate_and_expect_failure \
  "tax becomes blockable" \
  "  | .tax => []" \
  "  | .tax => [.duke]"

restore
trap - EXIT
lake build CoupResolution.Theorems >/dev/null
echo "mutation checks passed"
