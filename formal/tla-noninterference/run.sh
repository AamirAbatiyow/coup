#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")" && pwd)"
REPO="$(cd "$ROOT/../.." && pwd)"
TOOLS="$ROOT/tools"
JAR="$TOOLS/tla2tools.jar"
TLA_VERSION="v1.8.0"
TLA_SHA1="125b1b2e65ce3d6568a7a0d4b6305f3b64ecd23b"
TLA_URL="https://github.com/tlaplus/tlaplus/releases/download/${TLA_VERSION}/tla2tools.jar"

mkdir -p "$TOOLS" "$ROOT/traces" "$ROOT/mutation"

if ! command -v java >/dev/null 2>&1; then
  echo "Java is required to run TLC" >&2
  exit 1
fi

if [[ ! -f "$JAR" ]]; then
  echo "Downloading tla2tools.jar ${TLA_VERSION}"
  curl -fsSL -o "$JAR" "$TLA_URL"
fi

echo "${TLA_SHA1}  ${JAR}" | sha1sum -c -

if [[ ! -d "$REPO/node_modules" ]]; then
  (cd "$REPO" && npm ci)
fi
(cd "$REPO" && npm run build -w @coup/engine)

TLC=(java -Xmx3g -XX:+UseParallelGC -jar "$JAR" -deadlock -workers auto)

echo "== Clean non-interference model =="
(
  cd "$ROOT"
  rm -rf states
  "${TLC[@]}" -config NonInterference.cfg NonInterference.tla | tee traces/clean-tlc.txt
)
grep -q "Model checking completed. No error has been found." "$ROOT/traces/clean-tlc.txt"

echo "== Coverage tour trace =="
(
  cd "$ROOT"
  rm -rf states
  set +e
  "${TLC[@]}" -dumpTrace json traces/tour.json -config NonInterferenceTour.cfg NonInterferenceTour.tla | tee traces/tour-tlc.txt
  status=$?
  set -e
  # The tour invariant is expected to fail on the completed path so TLC dumps JSON.
  if [[ $status -eq 0 ]]; then
    echo "tour unexpectedly succeeded without producing a completion trace" >&2
    exit 1
  fi
)
test -f "$ROOT/traces/tour.json"
grep -q "Invariant TourIncomplete is violated" "$ROOT/traces/tour-tlc.txt"

echo "== Mutation: injected broadcast leak =="
(
  cd "$ROOT"
  rm -rf states
  set +e
  "${TLC[@]}" -dumpTrace json traces/mutant-counterexample.json -config NonInterferenceMutant.cfg NonInterferenceMutant.tla | tee traces/mutant-tlc.txt
  status=$?
  set -e
  if [[ $status -eq 0 ]]; then
    echo "mutant model unexpectedly passed" >&2
    exit 1
  fi
)
grep -q "Invariant NoSecretLeakToOpponentsInv is violated" "$ROOT/traces/mutant-tlc.txt"
(
  cd "$ROOT"
  python3 - <<'PY'
from pathlib import Path
text = Path("traces/mutant-tlc.txt").read_text()
idx = text.find("Error: Invariant")
Path("mutation/COUNTEREXAMPLE.txt").write_text(text[idx:] if idx >= 0 else text)
print("wrote mutation/COUNTEREXAMPLE.txt")
PY
)

echo "== Revert mutant: clean model again =="
(
  cd "$ROOT"
  rm -rf states
  "${TLC[@]}" -config NonInterference.cfg NonInterference.tla | tee traces/clean-tlc-rerun.txt
)
grep -q "Model checking completed. No error has been found." "$ROOT/traces/clean-tlc-rerun.txt"

echo "== TypeScript conformance replay =="
(
  cd "$REPO"
  npx tsx formal/tla-noninterference/conformance/replay-traces.ts \
    formal/tla-noninterference/traces/tour.json \
    formal/tla-noninterference/traces/mutant-counterexample.json
)

echo "TLA+ non-interference suite passed."
