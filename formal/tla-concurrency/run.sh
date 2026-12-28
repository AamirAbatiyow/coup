#!/usr/bin/env bash
# Machine-check the Coup WebSocket room model with TLC.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")" && pwd)"
cd "$ROOT"

TLA_VERSION="1.8.0"
TLA_SHA1="125b1b2e65ce3d6568a7a0d4b6305f3b64ecd23b"
JAR="${TLA2TOOLS_JAR:-$ROOT/tla2tools.jar}"
OUT="$ROOT/outputs"
TRACE_DIR="$ROOT/traces"
WORKERS="${TLC_WORKERS:-auto}"

mkdir -p "$OUT" "$TRACE_DIR"

need_java() {
  if ! command -v java >/dev/null 2>&1; then
    echo "Java is required to run TLC." >&2
    exit 1
  fi
}

fetch_jar() {
  if [[ -f "$JAR" ]]; then
    local got
    got="$(sha1sum "$JAR" | awk '{print $1}')"
    if [[ "$got" == "$TLA_SHA1" ]]; then
      return
    fi
    echo "Existing tla2tools.jar checksum mismatch; re-downloading." >&2
    rm -f "$JAR"
  fi
  local url="https://github.com/tlaplus/tlaplus/releases/download/v${TLA_VERSION}/tla2tools.jar"
  echo "Downloading TLC ${TLA_VERSION} from ${url}"
  curl -fsSL -o "$JAR" "$url"
  local got
  got="$(sha1sum "$JAR" | awk '{print $1}')"
  if [[ "$got" != "$TLA_SHA1" ]]; then
    echo "tla2tools.jar SHA1 mismatch: got $got expected $TLA_SHA1" >&2
    exit 1
  fi
}

run_tlc() {
  local name="$1"
  local cfg="$2"
  local log="$OUT/${name}.log"
  echo "== TLC ${name} (${cfg}) =="
  set +e
  java -XX:+UseParallelGC -Xmx2g -cp "$JAR" tlc2.TLC \
    -deadlock -workers "$WORKERS" -config "$cfg" CoupRoom \
    >"$log" 2>&1
  local status=$?
  set -e
  echo "$status" >"$OUT/${name}.exit"
  return 0
}

expect_ok() {
  local name="$1"
  local status
  status="$(cat "$OUT/${name}.exit")"
  if [[ "$status" != "0" ]] || ! grep -q "Model checking completed. No error has been found." "$OUT/${name}.log"; then
    echo "Expected ${name} to succeed. See $OUT/${name}.log" >&2
    tail -40 "$OUT/${name}.log" >&2
    exit 1
  fi
  grep -E "Model checking completed|distinct states found|depth of the complete" "$OUT/${name}.log" || true
}

expect_violation() {
  local name="$1"
  local invariant="$2"
  local status
  status="$(cat "$OUT/${name}.exit")"
  if [[ "$status" == "0" ]] || ! grep -q "Invariant ${invariant} is violated." "$OUT/${name}.log"; then
    echo "Expected ${name} to violate ${invariant}. See $OUT/${name}.log" >&2
    tail -40 "$OUT/${name}.log" >&2
    exit 1
  fi
  echo "${name}: violated ${invariant} as expected"
}

extract_trace() {
  local name="$1"
  local dest="$2"
  python3 - "$OUT/${name}.log" "$dest" <<'PY'
import sys
src, dest = sys.argv[1], sys.argv[2]
text = open(src, encoding="utf-8", errors="replace").read().splitlines()
keep = []
capture = False
for line in text:
    if line.startswith("Error:"):
        capture = True
    if capture:
        keep.append(line)
        if line.startswith("The depth of the complete") or line.startswith("Finished in"):
            break
open(dest, "w", encoding="utf-8").write("\n".join(keep) + "\n")
PY
}

need_java
fetch_jar

rm -rf "$ROOT/states" "$ROOT"/CoupRoom_TTrace_* 

echo "---- Real design: serialized queue + idempotency cache ----"
run_tlc real-challenge CoupRoomChallenge.cfg
expect_ok real-challenge
run_tlc real-block CoupRoomBlock.cfg
expect_ok real-block
run_tlc real-idem CoupRoomIdem.cfg
expect_ok real-idem
run_tlc real-reconnect CoupRoomReconnect.cfg
expect_ok real-reconnect

echo "---- Mutation: drop room lock and idempotency cache ----"
run_tlc mutant-nolock CoupRoomMutant.cfg
expect_violation mutant-nolock SingleWindowResolution
extract_trace mutant-nolock "$TRACE_DIR/mutant-no-lock.txt"

echo "---- Mutation: keep queue, drop idempotency cache ----"
run_tlc mutant-noidem CoupRoomMutantIdem.cfg
expect_violation mutant-noidem CommandIdempotency
extract_trace mutant-noidem "$TRACE_DIR/mutant-no-idempotency.txt"

echo "---- Residual: commands are not bound to window ids ----"
run_tlc strict-stale CoupRoomStrict.cfg
expect_violation strict-stale StrictDelayedWindow
extract_trace strict-stale "$TRACE_DIR/strict-delayed-window.txt"

echo "---- Revert to the real design and re-check ----"
run_tlc real-challenge-recheck CoupRoomChallenge.cfg
expect_ok real-challenge-recheck
run_tlc real-idem-recheck CoupRoomIdem.cfg
expect_ok real-idem-recheck

{
  echo "TLC suite completed at $(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo
  for name in real-challenge real-block real-idem real-reconnect mutant-nolock mutant-noidem strict-stale real-challenge-recheck real-idem-recheck; do
    echo "## ${name} exit=$(cat "$OUT/${name}.exit")"
    grep -E "Model checking completed|Invariant .* violated|distinct states found|depth of the complete|Finished in" "$OUT/${name}.log" || true
    echo
  done
} | tee "$OUT/SUMMARY.txt"

echo "All required TLC checks finished. Real design: 0 errors. Mutants: counterexamples recorded."
