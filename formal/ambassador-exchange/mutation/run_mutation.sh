#!/usr/bin/env bash
# Mutation test: a buggy return-index / membership check must
#   1. produce a concrete conservation counter-example, and
#   2. cause the original Lean conservation proof to fail.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

if ! command -v lake >/dev/null 2>&1; then
  echo "lake is required" >&2
  exit 1
fi

echo "== mutation: compiling verified library =="
lake build AmbassadorExchange >/dev/null

echo "== mutation: counter-example against buggy return check =="
lake env lean mutation/BuggyExchange.lean

echo "== mutation: patched engine must fail the conservation proof =="
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

# Recreate a tiny Lake project that reuses the verified modules except for a
# mutated returnCards: membership is widened to the remaining deck and the
# keep-length guard is deleted.
mkdir -p "$TMP/AmbassadorExchange"
cp lean-toolchain lakefile.lean "$TMP/"
cp AmbassadorExchange.lean "$TMP/" 2>/dev/null || true
cp AmbassadorExchange/Basic.lean "$TMP/AmbassadorExchange/"
cp AmbassadorExchange/Shuffle.lean "$TMP/AmbassadorExchange/"
cp AmbassadorExchange/Exchange.lean "$TMP/AmbassadorExchange/"
cp AmbassadorExchange/Theorems.lean "$TMP/AmbassadorExchange/"

python3 - "$TMP/AmbassadorExchange/Exchange.lean" << 'PY'
from pathlib import Path
import sys
path = Path(sys.argv[1])
text = path.read_text()
old = """    let pool := hand ++ drawn
    match findById pool id1, findById pool id2 with
    | some c1, some c2 =>
      let keep := keepAfterReturn pool id1 id2
      if keep.length ≠ hand.length then
        .rejected
      else
        .accepted keep (fisherYates (deck ++ [c1, c2]) seeds)
    | _, _ =>
      .rejected"""
new = """    let pool := hand ++ drawn
    -- MUTANT: widened membership check + dropped keep-length guard
    match findById (pool ++ deck) id1, findById (pool ++ deck) id2 with
    | some c1, some c2 =>
      let keep := keepAfterReturn pool id1 id2
      .accepted keep (fisherYates (deck ++ [c1, c2]) seeds)
    | _, _ =>
      .rejected"""
if old not in text:
    raise SystemExit("mutation site not found in Exchange.lean")
path.write_text(text.replace(old, new, 1))
PY

# The mutant library must not typecheck the original conservation proofs.
set +e
(
  cd "$TMP"
  lake build AmbassadorExchange.Theorems
) >"$TMP/mutant-build.log" 2>&1
status=$?
set -e

if [[ $status -eq 0 ]]; then
  echo "MUTATION TEST FAILED: buggy return check still proved conservation" >&2
  cat "$TMP/mutant-build.log" >&2
  exit 1
fi

echo "mutation: buggy return check correctly failed the Lean proof"
echo "mutation: counter-example compiled"
