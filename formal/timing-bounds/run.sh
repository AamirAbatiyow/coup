#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
HERE="$(cd "$(dirname "$0")" && pwd)"
CACHE="$HERE/.cache"
TLA_JAR="$CACHE/tla2tools.jar"
TLA_URL="https://github.com/tlaplus/tlaplus/releases/download/v1.8.0/tla2tools.jar"

cd "$ROOT"

echo "== timing-bounds: extract live constants =="
python3 "$HERE/extract_constants.py" > "$HERE/constants.json"

if ! python3 -c "import z3" >/dev/null 2>&1; then
  echo "== installing z3-solver =="
  python3 -m pip install --user z3-solver
fi

if ! command -v java >/dev/null 2>&1; then
  echo "java is required for TLC" >&2
  exit 1
fi

mkdir -p "$CACHE"
if [[ ! -f "$TLA_JAR" ]]; then
  echo "== downloading tla2tools.jar =="
  curl -fsSL -o "$TLA_JAR" "$TLA_URL"
fi

echo "== engine build =="
npm run build -w @coup/engine >/dev/null

echo "== AFK match window simulation =="
AFK_JSON="$(npx tsx "$HERE/afk_match_bound.ts")"
echo "$AFK_JSON"
AFK_WINDOWS="$(python3 -c "import json,sys; print(json.loads(sys.argv[1])['maxWindows'])" "$AFK_JSON")"

echo "== Z3 SMT proofs =="
python3 "$HERE/smt/run_all.py" "$AFK_WINDOWS"

run_tlc() {
  local config="$1"
  local module="$2"
  local out="$3"
  (
    cd "$HERE/tla"
    java -XX:+UseParallelGC -cp "$TLA_JAR" tlc2.TLC -deadlock -metadir "$CACHE/tlc-states" -config "$config" "$module" | tee "$out"
  )
}

echo "== TLC clean timing model =="
run_tlc CoupTiming.cfg CoupTiming.tla "$CACHE/tlc-clean.log"
grep -q "Model checking completed. No error has been found." "$CACHE/tlc-clean.log"

echo "== TLC mutation: phase-version check removed =="
set +e
run_tlc CoupTimingMutant.cfg CoupTiming.tla "$CACHE/tlc-mutant.log"
MUTANT_STATUS=$?
set -e
if grep -q "Model checking completed. No error has been found." "$CACHE/tlc-mutant.log"; then
  echo "mutation failed: TLC did not catch the timer/action race" >&2
  exit 1
fi
grep -q "Invariant NoTimerRace is violated" "$CACHE/tlc-mutant.log"
echo "TLC caught mutant race (status $MUTANT_STATUS)"

echo "== TLC mutation: reconnect deadline reset =="
set +e
run_tlc CoupTimingReconnectMutant.cfg CoupTiming.tla "$CACHE/tlc-reconnect.log"
set -e
if grep -q "Model checking completed. No error has been found." "$CACHE/tlc-reconnect.log"; then
  echo "mutation failed: TLC did not catch reconnect window extension" >&2
  exit 1
fi
grep -q "Invariant BoundedWindowDuration is violated" "$CACHE/tlc-reconnect.log"

echo "== TLC queue bounds =="
run_tlc QueueBounds.cfg QueueBounds.tla "$CACHE/tlc-queue.log"
grep -q "Model checking completed. No error has been found." "$CACHE/tlc-queue.log"

echo "== runtime probe against live server =="
npx tsx "$HERE/runtime_probe.ts"

echo "TIMING-BOUNDS SUITE PASS"
