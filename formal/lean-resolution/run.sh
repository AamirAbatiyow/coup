#!/usr/bin/env bash
# Build the Lean resolution package and reject sorry, native_decide, and custom axioms.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")" && pwd)"
cd "$ROOT"

if [[ ! -x "$HOME/.elan/bin/elan" ]] && ! command -v lake >/dev/null 2>&1; then
  curl https://elan.lean-lang.org/elan-init.sh -sSf | sh -s -- -y --default-toolchain none
fi
if [[ -f "$HOME/.elan/env" ]]; then
  # shellcheck disable=SC1091
  source "$HOME/.elan/env"
fi

if ! command -v lake >/dev/null 2>&1; then
  echo "lake is not available after elan setup" >&2
  exit 1
fi

if grep -R --include='*.lean' -nE '\bsorry\b|\bnative_decide\b' "$ROOT"; then
  echo "forbidden tactic found: sorry or native_decide" >&2
  exit 1
fi

lake build

AXIOM_LOG="$(mktemp)"
trap 'rm -f "$AXIOM_LOG"' EXIT
lake env lean CoupResolution/CheckAxioms.lean | tee "$AXIOM_LOG"

if grep -E 'sorryAx|Lean\.ofReduceBool|Lean\.trustCompiler' "$AXIOM_LOG"; then
  echo "proof depends on sorry or native evaluation" >&2
  exit 1
fi

python3 - "$AXIOM_LOG" <<'PY'
import re, sys
allowed = {"propext", "Classical.choice", "Quot.sound"}
text = open(sys.argv[1], encoding="utf-8").read()
found = False
for line in text.splitlines():
    if "depends on axioms:" not in line and "does not depend on any axioms" not in line:
        continue
    found = True
    if "does not depend on any axioms" in line:
        continue
    names = re.findall(r"\[(.*)\]", line)
    if not names:
        raise SystemExit(f"could not parse axiom line: {line}")
    axioms = [part.strip() for part in names[0].split(",") if part.strip()]
    extra = [name for name in axioms if name not in allowed]
    if extra:
        raise SystemExit(f"custom axioms: {extra} in {line}")
if not found:
    raise SystemExit("no #print axioms output")
print("axiom check passed")
PY
