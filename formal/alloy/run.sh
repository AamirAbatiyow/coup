#!/usr/bin/env bash
# Run the Coup Alloy model with Alloy's SAT-based bounded analyzer.
# Real assertions must hold (expect 0). The mutation file must yield
# counterexamples (expect 1). Exit non-zero if any command misses its expect.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")" && pwd)"
CACHE="${ROOT}/.alloy"
JAR="${ALLOY_JAR:-$CACHE/org.alloytools.alloy.dist.jar}"
VERSION="6.2.0"
SHA256="6b8c1cb5bc93bedfc7c61435c4e1ab6e688a242dc702a394628d9a9801edb78d"
URL="https://github.com/AlloyTools/org.alloytools.alloy/releases/download/v${VERSION}/org.alloytools.alloy.dist.jar"
SOLVER="${ALLOY_SOLVER:-glucose}"
OUT="${ROOT}/out"

need_java() {
  if ! command -v java >/dev/null 2>&1; then
    echo "Java is required (17+). Install a JDK and re-run." >&2
    exit 1
  fi
  java -version
}

fetch_jar() {
  mkdir -p "$CACHE"
  if [[ -f "$JAR" ]]; then
    if echo "${SHA256}  ${JAR}" | sha256sum -c --status; then
      return
    fi
    echo "Cached Alloy JAR failed checksum; downloading again." >&2
    rm -f "$JAR"
  fi
  echo "Downloading Alloy ${VERSION} from ${URL}"
  curl -fsSL -o "$JAR" -L "$URL"
  echo "${SHA256}  ${JAR}" | sha256sum -c
}

run_model() {
  local model="$1"
  local dest="$2"
  echo
  echo "=== Alloy exec ${model} (solver=${SOLVER}) ==="
  java -jar "$JAR" exec --command '*' --solver "$SOLVER" --force --output "$dest" --type text "$model"
}

summarize() {
  local receipt="$1"
  python3 - "$receipt" << 'PY'
import json, sys
path = sys.argv[1]
data = json.load(open(path))
print(f"solver={data.get('solver')} receipt={path}")
failed = False
for name, cmd in data["commands"].items():
    sols = cmd.get("solution") or []
    instances = 0
    duration = None
    if sols:
        instances = len(sols[0].get("instances") or [])
        duration = sols[0].get("duration")
    expects = cmd.get("expects")
    kind = cmd.get("type")
    source = cmd.get("source") or ""
    if expects is None and "expect 0" in source:
        expects = 0
    if expects is None and "expect 1" in source:
        expects = 1
    # Alloy omits solution/expects on an UNSAT check; that is 0 instances.
    if kind == "check" and not sols:
        instances = 0
    status = "ok"
    if expects == 0 and instances != 0:
        status = "UNEXPECTED_COUNTEREXAMPLE"
        failed = True
    if expects == 1 and instances == 0:
        status = "MISSING_INSTANCE"
        failed = True
    verdict = "UNSAT" if kind == "check" and instances == 0 else ("SAT" if instances else "UNSAT")
    print(f"  {kind:5} {name:28} expect={expects} instances={instances} {verdict} duration_ms={duration} {status}")
sys.exit(1 if failed else 0)
PY
}

need_java
fetch_jar
java -jar "$JAR" version

mkdir -p "$OUT"
rm -rf "$OUT/real" "$OUT/mutation"

run_model "$ROOT/coup.als" "$OUT/real"
summarize "$OUT/real/receipt.json"

run_model "$ROOT/coup_mutation.als" "$OUT/mutation"
summarize "$OUT/mutation/receipt.json"

echo
echo "Alloy analysis finished: real assertions held; mutation produced counterexamples."
