#!/usr/bin/env bash
# Machine-check the room lifecycle model with TLC, then run mutation proofs.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")" && pwd)"
cd "$ROOT"

JAR="${TLA2TOOLS_JAR:-$ROOT/tla2tools.jar}"
JAVA_BIN="${JAVA_BIN:-java}"
WORKERS="${TLC_WORKERS:-auto}"
HEAP="${TLC_HEAP:-2g}"

need_java() {
  if ! command -v "$JAVA_BIN" >/dev/null 2>&1; then
    echo "Java is required to run TLC." >&2
    exit 1
  fi
}

fetch_jar() {
  if [[ -f "$JAR" ]]; then
    return
  fi
  local url="https://github.com/tlaplus/tlaplus/releases/download/v1.8.0/tla2tools.jar"
  echo "Downloading tla2tools.jar from $url"
  if command -v curl >/dev/null 2>&1; then
    curl -fsSL -o "$JAR" "$url"
  elif command -v wget >/dev/null 2>&1; then
    wget -q -O "$JAR" "$url"
  else
    echo "Need curl or wget to download tla2tools.jar" >&2
    exit 1
  fi
}

tlc() {
  "$JAVA_BIN" -XX:+UseParallelGC -Xmx"$HEAP" -cp "$JAR" tlc2.TLC \
    -workers "$WORKERS" -noGenerateSpecTE "$@"
}

mkdir -p traces scratch

need_java
fetch_jar

echo "=== TLC clean safety check ==="
tlc -config RoomLifecycleSafety.cfg -metadir states/clean-safety RoomLifecycle.tla \
  | tee traces/clean-safety.txt
grep -q "Model checking completed. No error has been found." traces/clean-safety.txt

echo "=== TLC clean liveness check ==="
tlc -config RoomLifecycle.cfg -metadir states/clean-live RoomLifecycle.tla \
  | tee traces/clean-liveness.txt
grep -q "Model checking completed. No error has been found." traces/clean-liveness.txt

echo "=== Mutation: skip host transfer (expect HostAlwaysValid violation) ==="
set +e
tlc -config scratch/BrokenHostTransfer.cfg -metadir states/mut-host RoomLifecycle.tla \
  | tee traces/mutation-host-transfer.txt
host_status=${PIPESTATUS[0]}
set -e
if [[ "$host_status" -eq 0 ]]; then
  echo "Mutation BrokenHostTransfer unexpectedly passed." >&2
  exit 1
fi
grep -q "Invariant HostAlwaysValid is violated" traces/mutation-host-transfer.txt

echo "=== Mutation: dirty rematch (expect RematchCleanReset violation) ==="
set +e
tlc -config scratch/BrokenRematch.cfg -metadir states/mut-rematch RoomLifecycle.tla \
  | tee traces/mutation-rematch.txt
rematch_status=${PIPESTATUS[0]}
set -e
if [[ "$rematch_status" -eq 0 ]]; then
  echo "Mutation BrokenRematch unexpectedly passed." >&2
  exit 1
fi
grep -q "Invariant RematchCleanReset is violated" traces/mutation-rematch.txt

echo "=== Revert mutations: clean safety re-check ==="
tlc -config RoomLifecycleSafety.cfg -metadir states/clean-revert RoomLifecycle.tla \
  | tee traces/clean-revert.txt
grep -q "Model checking completed. No error has been found." traces/clean-revert.txt

echo
echo "LIFECYCLE TLC PASS"
echo "Clean safety, clean liveness, both mutations caught, clean revert confirmed."
