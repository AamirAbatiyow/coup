#!/usr/bin/env bash
# One-command TLC verification for the Coup core state machine.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")" && pwd)"
cd "$ROOT"

TLA_VERSION="v1.8.0"
TLA_URL="https://github.com/tlaplus/tlaplus/releases/download/${TLA_VERSION}/tla2tools.jar"
TLA_SHA1="125b1b2e65ce3d6568a7a0d4b6305f3b64ecd23b"
JAR="$ROOT/tla2tools.jar"
OUT="$ROOT/out"
SCRATCH="$ROOT/scratch"
WORKERS="${TLC_WORKERS:-auto}"
HEAP="${TLC_HEAP:-2g}"

mkdir -p "$OUT" "$ROOT/mutation"

need_java() {
  if ! command -v java >/dev/null 2>&1; then
    echo "Java is required to run TLC." >&2
    exit 1
  fi
}

ensure_jar() {
  if [[ -f "$JAR" ]]; then
    local have
    have="$(sha1sum "$JAR" | awk '{print $1}')"
    if [[ "$have" == "$TLA_SHA1" ]]; then
      return
    fi
    echo "Existing tla2tools.jar checksum mismatch; re-downloading."
    rm -f "$JAR"
  fi
  echo "Downloading tla2tools.jar ${TLA_VERSION}..."
  curl -fsSL -o "$JAR" "$TLA_URL"
  local have
  have="$(sha1sum "$JAR" | awk '{print $1}')"
  if [[ "$have" != "$TLA_SHA1" ]]; then
    echo "tla2tools.jar SHA1 mismatch: got $have expected $TLA_SHA1" >&2
    exit 1
  fi
}

run_tlc() {
  local spec="$1"
  local cfg="$2"
  local metadir="$3"
  local log="$4"
  java -XX:+UseParallelGC -Xmx"$HEAP" -jar "$JAR" \
    -workers "$WORKERS" \
    -config "$cfg" \
    -metadir "$metadir" \
    "$spec" | tee "$log"
}

extract_stats() {
  local log="$1"
  grep -E "Model checking completed|distinct states found|depth of the complete state graph|states generated" "$log" || true
}

need_java
ensure_jar

echo "== Parse Coup.tla =="
java -cp "$JAR" tla2sany.SANY Coup.tla | tee "$OUT/sany.log"

echo "== TLC: 2-player bounded model (Coup2.cfg) =="
rm -rf "$OUT/states2"
run_tlc Coup.tla Coup2.cfg "$OUT/states2" "$OUT/tlc-pass.log"
if ! grep -q "Model checking completed. No error has been found." "$OUT/tlc-pass.log"; then
  echo "TLC did not complete cleanly on the original spec." >&2
  exit 1
fi
extract_stats "$OUT/tlc-pass.log"

echo "== Mutation proof: scratch copy drops a revealed card =="
rm -rf "$SCRATCH"
mkdir -p "$SCRATCH"
cp Coup.tla Coup2.cfg "$SCRATCH/"
python3 - "$SCRATCH/Coup.tla" <<'PY'
from pathlib import Path
import sys
path = Path(sys.argv[1])
text = path.read_text()
old = """         rev == [revealed EXCEPT ![losePlayer] =
                   BagAdd(revealed[losePlayer], role)]"""
new = """         rev == revealed  \\* MUTANT: lost influence vanishes"""
if old not in text:
    raise SystemExit("mutation site not found in scratch spec")
path.write_text(text.replace(old, new, 1))
PY

set +e
rm -rf "$SCRATCH/states"
(
  cd "$SCRATCH"
  java -XX:+UseParallelGC -Xmx"$HEAP" -jar "$JAR" \
    -workers "$WORKERS" \
    -config Coup2.cfg \
    -metadir states \
    Coup.tla
) > "$OUT/tlc-mutant.log" 2>&1
mut_status=$?
set -e

if [[ "$mut_status" -eq 0 ]] || grep -q "Model checking completed. No error has been found." "$OUT/tlc-mutant.log"; then
  echo "Mutation proof failed: TLC did not catch the injected bug." >&2
  cat "$OUT/tlc-mutant.log" >&2
  exit 1
fi
if ! grep -q "Invariant CardConservation is violated." "$OUT/tlc-mutant.log"; then
  echo "Mutation proof failed: expected CardConservation counterexample." >&2
  cat "$OUT/tlc-mutant.log" >&2
  exit 1
fi

{
  echo "Mutation: applyReveal / Reveal drops the lost card instead of moving it to revealed."
  echo "Expected: TLC finds a CardConservation counterexample."
  echo
  cat "$OUT/tlc-mutant.log"
} > "$ROOT/mutation/counterexample.txt"

echo "TLC caught the mutant. Counterexample written to mutation/counterexample.txt"

echo "== Revert scratch mutant and re-check original spec =="
rm -rf "$SCRATCH"
rm -rf "$OUT/states2-recheck"
run_tlc Coup.tla Coup2.cfg "$OUT/states2-recheck" "$OUT/tlc-recheck.log"
if ! grep -q "Model checking completed. No error has been found." "$OUT/tlc-recheck.log"; then
  echo "Original spec failed the post-mutation recheck." >&2
  exit 1
fi
extract_stats "$OUT/tlc-recheck.log"

echo
echo "Formal verification completed with 0 TLC errors on the original spec."
extract_stats "$OUT/tlc-pass.log"
