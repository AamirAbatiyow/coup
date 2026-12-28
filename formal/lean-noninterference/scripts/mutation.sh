#!/usr/bin/env bash
# Mutation test: leaking even one opponent card must break the Lean proof.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

PROJECT="$ROOT/CoupNoninterference/Project.lean"
BACKUP="$(mktemp)"
cp "$PROJECT" "$BACKUP"

restore() {
  cp "$BACKUP" "$PROJECT"
  rm -f "$BACKUP"
}
trap restore EXIT

python3 - "$PROJECT" <<'PY'
from pathlib import Path
import sys
path = Path(sys.argv[1])
text = path.read_text()
old = """def projectPlayer (viewer : Viewer) (player : PlayerState) : ProjectedPlayer :=
  let own := viewerOwns viewer player.id
  { id := player.id
    coins := player.coins
    influenceCount := player.influences.length
    influences := player.influences.map (projectInfluence own)
    revealed := player.revealed
    eliminated := !(isAlive player) }"""
new = """def projectPlayer (viewer : Viewer) (player : PlayerState) : ProjectedPlayer :=
  let own := viewerOwns viewer player.id
  { id := player.id
    coins := player.coins
    influenceCount := player.influences.length
    influences :=
      if own then player.influences.map visibleCard
      else
        match player.influences with
        | [] => []
        | c :: cs => visibleCard c :: cs.map (fun _ => hiddenCard)
    revealed := player.revealed
    eliminated := !(isAlive player) }"""
if old not in text:
    raise SystemExit("mutation.sh: could not find projectPlayer to mutate")
path.write_text(text.replace(old, new, 1))
PY

set +e
lake build CoupNoninterference.Theorems >/tmp/fv07-mutation-build.log 2>&1
status=$?
set -e

if [[ "$status" -eq 0 ]]; then
  echo "MUTATION TEST FAILED: leaky projection still proved non-interference" >&2
  cat /tmp/fv07-mutation-build.log >&2
  exit 1
fi

echo "MUTATION COMPILE-FAIL PASS: leaking one opponent card broke the Lean proof"
# Restore before the honest rebuild in the trap, then rebuild to leave a clean tree.
restore
trap - EXIT
lake build CoupNoninterference >/dev/null
echo "MUTATION RESTORE PASS"
