#!/usr/bin/env bash
# Unified formal verification gate for Coup.
# Default: fast, deterministic checks suitable for every PR.
# --full: exhaustive multi-million-state TLC plus full Z3 BMC horizons.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

FULL=0
for arg in "$@"; do
  case "$arg" in
    --full) FULL=1 ;;
    -h|--help)
      cat <<'EOF'
Usage: ./scripts/verify-formal.sh [--full]

  default  Fast TLC bounds, Z3 inductive proofs with short BMC, Lean, live checks
  --full   Exhaustive TLA+ core (Coup2.cfg), WS reconnect graph, full Z3 BMC
EOF
      exit 0
      ;;
    *)
      echo "verify-formal: unknown argument: $arg" >&2
      exit 2
      ;;
  esac
done

CACHE="$ROOT/formal/.cache"
TLA_JAR="$CACHE/tla2tools.jar"
TLA_URL="https://github.com/tlaplus/tlaplus/releases/download/v1.8.0/tla2tools.jar"
TLA_SHA1="125b1b2e65ce3d6568a7a0d4b6305f3b64ecd23b"
WORKERS="${TLC_WORKERS:-auto}"
HEAP="${TLC_HEAP:-2g}"
OUT="$CACHE/out"
mkdir -p "$CACHE" "$OUT"

RESULTS=()
FAILED=0

record() {
  local name="$1"
  local status="$2"
  local detail="$3"
  RESULTS+=("$status|$name|$detail")
  if [[ "$status" != "PASS" ]]; then
    FAILED=1
  fi
}

die() {
  echo "verify-formal: $*" >&2
  exit 1
}

need_cmd() {
  command -v "$1" >/dev/null 2>&1 || die "missing required command: $1"
}

ensure_java() {
  if command -v java >/dev/null 2>&1; then
    return
  fi
  if command -v apt-get >/dev/null 2>&1; then
    echo "verify-formal: installing OpenJDK"
    if command -v sudo >/dev/null 2>&1; then
      sudo apt-get update -y
      sudo DEBIAN_FRONTEND=noninteractive apt-get install -y openjdk-21-jre-headless
    else
      apt-get update -y
      DEBIAN_FRONTEND=noninteractive apt-get install -y openjdk-21-jre-headless
    fi
  fi
  command -v java >/dev/null 2>&1 || die "Java is required to run TLC"
}

ensure_tla() {
  if [[ -f "$TLA_JAR" ]]; then
    local have
    have="$(sha1sum "$TLA_JAR" | awk '{print $1}')"
    if [[ "$have" == "$TLA_SHA1" ]]; then
      return
    fi
    rm -f "$TLA_JAR"
  fi
  echo "verify-formal: downloading tla2tools.jar v1.8.0"
  need_cmd curl
  curl -fsSL -o "$TLA_JAR" "$TLA_URL"
  local have
  have="$(sha1sum "$TLA_JAR" | awk '{print $1}')"
  if [[ "$have" != "$TLA_SHA1" ]]; then
    die "tla2tools.jar SHA1 mismatch: got $have"
  fi
}

ensure_z3() {
  if python3 -c "import z3" >/dev/null 2>&1; then
    return
  fi
  echo "verify-formal: installing z3-solver"
  python3 -m pip install --user z3-solver >/dev/null || python3 -m pip install --break-system-packages z3-solver >/dev/null
  python3 -c "import z3" >/dev/null 2>&1 || die "z3-solver is required"
}

ensure_lean() {
  export PATH="${HOME}/.elan/bin:${PATH}"
  if command -v lake >/dev/null 2>&1 && command -v lean >/dev/null 2>&1; then
    return
  fi
  echo "verify-formal: installing Lean via elan"
  need_cmd curl
  curl -sSf https://elan.lean-lang.org/elan-init.sh | sh -s -- -y --default-toolchain none
  export PATH="${HOME}/.elan/bin:${PATH}"
  command -v lake >/dev/null 2>&1 || die "lake is required"
}

run_tlc() {
  local workdir="$1"
  local module="$2"
  local cfg="$3"
  local log="$4"
  shift 4
  (
    cd "$workdir"
    java -XX:+UseParallelGC -Xmx"$HEAP" -cp "$TLA_JAR" tlc2.TLC \
      -workers "$WORKERS" \
      -metadir "$CACHE/tlc-states" \
      -config "$cfg" \
      "$@" \
      "$module"
  ) >"$log" 2>&1
}

tlc_ok() {
  grep -q "Model checking completed. No error has been found." "$1"
}

print_table() {
  echo
  echo "Formal verification summary"
  echo "------------------------------------------------------------"
  printf "%-6s  %-34s  %s\n" "RESULT" "CHECK" "DETAIL"
  echo "------------------------------------------------------------"
  local row status name detail
  for row in "${RESULTS[@]}"; do
    IFS='|' read -r status name detail <<<"$row"
    printf "%-6s  %-34s  %s\n" "$status" "$name" "$detail"
  done
  echo "------------------------------------------------------------"
  if [[ "$FAILED" -eq 0 ]]; then
    echo "All formal checks passed."
  else
    echo "One or more formal checks failed."
  fi
}

need_cmd node
need_cmd npm
need_cmd python3
need_cmd sha1sum
ensure_java
ensure_tla
ensure_z3
ensure_lean

if [[ ! -d "$ROOT/node_modules" ]]; then
  echo "verify-formal: installing npm dependencies"
  npm ci
fi

echo "verify-formal: building @coup/engine"
npm run build -w @coup/engine >/dev/null

MODE="fast"
CORE_MODULE="CoupFast.tla"
CORE_CFG="CoupFast.cfg"
CORE_TLC_FLAGS=(-deadlock)
Z3_N2=4
Z3_N3=3
WS_CONFIGS=(CoupRoomChallenge.cfg CoupRoomBlock.cfg CoupRoomIdem.cfg CoupRoomStrict.cfg)
if [[ "$FULL" -eq 1 ]]; then
  MODE="full"
  CORE_MODULE="Coup.tla"
  CORE_CFG="Coup2.cfg"
  CORE_TLC_FLAGS=(-deadlock)
  Z3_N2=12
  Z3_N3=8
  WS_CONFIGS=(CoupRoomChallenge.cfg CoupRoomBlock.cfg CoupRoomIdem.cfg CoupRoomReconnect.cfg CoupRoomStrict.cfg)
fi
echo "verify-formal: mode=$MODE"

# ----- TLA+ core -----
echo "verify-formal: TLA+ core ($CORE_CFG)"
if run_tlc "$ROOT/formal/tla-core" "$CORE_MODULE" "$CORE_CFG" "$OUT/tla-core.log" "${CORE_TLC_FLAGS[@]}" && tlc_ok "$OUT/tla-core.log"; then
  detail="$(grep -E "distinct states found" "$OUT/tla-core.log" | tail -1 | sed 's/^[[:space:]]*//')"
  record "TLA+ core engine" "PASS" "${detail:-0 errors}"
else
  record "TLA+ core engine" "FAIL" "see formal/.cache/out/tla-core.log"
  tail -30 "$OUT/tla-core.log" >&2 || true
fi

echo "verify-formal: TLA+ core mutation"
SCRATCH="$CACHE/tla-core-scratch"
rm -rf "$SCRATCH"
mkdir -p "$SCRATCH"
cp "$ROOT/formal/tla-core/Coup.tla" "$ROOT/formal/tla-core/$CORE_CFG" "$SCRATCH/"
if [[ -f "$ROOT/formal/tla-core/CoupFast.tla" ]]; then
  cp "$ROOT/formal/tla-core/CoupFast.tla" "$SCRATCH/"
fi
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
run_tlc "$SCRATCH" "$CORE_MODULE" "$CORE_CFG" "$OUT/tla-core-mutant.log" "${CORE_TLC_FLAGS[@]}"
set -e
if grep -q "Invariant CardConservation is violated." "$OUT/tla-core-mutant.log"; then
  record "TLA+ core mutation" "PASS" "CardConservation counterexample"
else
  record "TLA+ core mutation" "FAIL" "mutant was not caught"
fi

# ----- TLA+ WebSocket concurrency -----
echo "verify-formal: TLA+ WebSocket concurrency"
ws_fail=0
for cfg in "${WS_CONFIGS[@]}"; do
  name="${cfg%.cfg}"
  if run_tlc "$ROOT/formal/tla-concurrency" CoupRoom.tla "$cfg" "$OUT/${name}.log" -deadlock && tlc_ok "$OUT/${name}.log"; then
    :
  else
    ws_fail=1
    echo "TLC failed for $cfg" >&2
    tail -20 "$OUT/${name}.log" >&2 || true
  fi
done
if [[ "$ws_fail" -eq 0 ]]; then
  record "TLA+ WS concurrency" "PASS" "windowId/turnId bound; strict delayed window holds"
else
  record "TLA+ WS concurrency" "FAIL" "see formal/.cache/out/CoupRoom*.log"
fi

echo "verify-formal: TLA+ WS mutants"
set +e
run_tlc "$ROOT/formal/tla-concurrency" CoupRoom.tla CoupRoomMutant.cfg "$OUT/CoupRoomMutant.log" -deadlock
run_tlc "$ROOT/formal/tla-concurrency" CoupRoom.tla CoupRoomMutantIdem.cfg "$OUT/CoupRoomMutantIdem.log" -deadlock
run_tlc "$ROOT/formal/tla-concurrency" CoupRoom.tla CoupRoomMutantWindow.cfg "$OUT/CoupRoomMutantWindow.log" -deadlock
set -e
if { grep -q "Invariant SingleWindowResolution is violated." "$OUT/CoupRoomMutant.log" \
    || grep -q "Invariant Linearizability is violated." "$OUT/CoupRoomMutant.log"; } \
  && grep -q "Invariant CommandIdempotency is violated." "$OUT/CoupRoomMutantIdem.log" \
  && grep -q "Invariant StrictDelayedWindow is violated." "$OUT/CoupRoomMutantWindow.log"; then
  record "TLA+ WS mutants" "PASS" "lock, cache, and window-binding mutants caught"
else
  record "TLA+ WS mutants" "FAIL" "expected mutant counterexamples missing"
fi

# ----- TLA+ non-interference -----
echo "verify-formal: TLA+ non-interference"
NI="$ROOT/formal/tla-noninterference"
NI_TRACE="$CACHE/ni-traces"
mkdir -p "$NI_TRACE"
if run_tlc "$NI" NonInterference.tla NonInterference.cfg "$OUT/ni-clean.log" -deadlock && tlc_ok "$OUT/ni-clean.log"; then
  record "TLA+ non-interference" "PASS" "no hidden-card leakage"
else
  record "TLA+ non-interference" "FAIL" "see formal/.cache/out/ni-clean.log"
fi

set +e
(
  cd "$NI"
  java -XX:+UseParallelGC -Xmx"$HEAP" -cp "$TLA_JAR" tlc2.TLC \
    -workers "$WORKERS" -deadlock \
    -metadir "$CACHE/tlc-states" \
    -dumpTrace json "$NI_TRACE/tour.json" \
    -config NonInterferenceTour.cfg NonInterferenceTour.tla
) >"$OUT/ni-tour.log" 2>&1
(
  cd "$NI"
  java -XX:+UseParallelGC -Xmx"$HEAP" -cp "$TLA_JAR" tlc2.TLC \
    -workers "$WORKERS" -deadlock \
    -metadir "$CACHE/tlc-states" \
    -dumpTrace json "$NI_TRACE/mutant-counterexample.json" \
    -config NonInterferenceMutant.cfg NonInterferenceMutant.tla
) >"$OUT/ni-mutant.log" 2>&1
set -e
if grep -q "Invariant TourIncomplete is violated" "$OUT/ni-tour.log" \
  && grep -q "Invariant NoSecretLeakToOpponentsInv is violated" "$OUT/ni-mutant.log" \
  && [[ -f "$NI_TRACE/tour.json" ]] \
  && [[ -f "$NI_TRACE/mutant-counterexample.json" ]]; then
  if npx tsx "$NI/conformance/replay-traces.ts" "$NI_TRACE/tour.json" "$NI_TRACE/mutant-counterexample.json" >"$OUT/ni-replay.log" 2>&1; then
    record "TLA+ NI replay/mutant" "PASS" "tour replayed; leak mutant caught"
  else
    record "TLA+ NI replay/mutant" "FAIL" "TypeScript replay failed"
    tail -20 "$OUT/ni-replay.log" >&2 || true
  fi
else
  record "TLA+ NI replay/mutant" "FAIL" "tour or mutant TLC did not produce the expected traces"
fi

# ----- Timer liveness -----
echo "verify-formal: TLA+ timer liveness"
if run_tlc "$ROOT/formal/tla-timing" CoupTimer.tla CoupTimer.cfg "$OUT/timer.log" && tlc_ok "$OUT/timer.log"; then
  record "TLA+ timer liveness" "PASS" "window closes by TMax"
else
  record "TLA+ timer liveness" "FAIL" "see formal/.cache/out/timer.log"
fi
set +e
run_tlc "$ROOT/formal/tla-timing" CoupTimer.tla CoupTimerMutant.cfg "$OUT/timer-mutant.log"
set -e
if grep -Eq "Temporal properties were violated|Deadlock reached|Error:" "$OUT/timer-mutant.log" \
  && ! tlc_ok "$OUT/timer-mutant.log"; then
  record "TLA+ timer mutant" "PASS" "disabled timeout breaks liveness"
else
  record "TLA+ timer mutant" "FAIL" "timeout mutant was not caught"
fi

# ----- Z3 SMT -----
echo "verify-formal: Z3 SMT invariant/witness verifier"
export COUP_Z3_BMC_N2="$Z3_N2"
export COUP_Z3_BMC_N3="$Z3_N3"
export PYTHONUNBUFFERED=1
if python3 "$ROOT/formal/z3-smt/run_all.py" >"$OUT/z3.log" 2>&1; then
  unsat="$(python3 -c "import json; print(json.load(open('formal/z3-smt/out/results.json'))['proofs']['unsat'])")"
  conf="$(python3 -c "import json; d=json.load(open('formal/z3-smt/out/results.json'))['conformance']; print(f\"{d['passed']}/{d['total']}\")")"
  record "Z3 SMT proofs/witnesses" "PASS" "${unsat} unsat; engine ${conf}"
else
  record "Z3 SMT proofs/witnesses" "FAIL" "see formal/.cache/out/z3.log"
  tail -30 "$OUT/z3.log" >&2 || true
fi

echo "verify-formal: Z3 ambassador exchange bounds"
if python3 "$ROOT/formal/ambassador-exchange/z3/verify_exchange.py" >"$OUT/z3-exchange.log" 2>&1; then
  record "Z3 ambassador exchange" "PASS" "bounded conservation/shuffle"
else
  record "Z3 ambassador exchange" "FAIL" "see formal/.cache/out/z3-exchange.log"
  tail -20 "$OUT/z3-exchange.log" >&2 || true
fi

# ----- Lean 4 -----
echo "verify-formal: Lean 4 conservation"
LEAN_CONS="$ROOT/formal/lean-conservation"
if grep -R --include='*.lean' -nE '\b(sorry|admit|native_decide)\b' "$LEAN_CONS/CoupConservation" "$LEAN_CONS/CoupConservation.lean" "$LEAN_CONS/PrintAxioms.lean" >/dev/null; then
  record "Lean 4 conservation" "FAIL" "sorry/admit/native_decide found"
else
  if (cd "$LEAN_CONS" && lake build && lake env lean PrintAxioms.lean) >"$OUT/lean-cons.log" 2>&1 \
    && ! grep -q "sorryAx" "$OUT/lean-cons.log" \
    && bash "$LEAN_CONS/test/mutation.sh" >>"$OUT/lean-cons.log" 2>&1; then
    record "Lean 4 conservation" "PASS" "card/coin proofs; 0 sorry"
  else
    record "Lean 4 conservation" "FAIL" "see formal/.cache/out/lean-cons.log"
    tail -30 "$OUT/lean-cons.log" >&2 || true
  fi
fi

echo "verify-formal: Lean 4 ambassador exchange"
LEAN_EX="$ROOT/formal/ambassador-exchange"
if grep -RInE --include='*.lean' '(^|[^[:alnum:]_])(sorry|native_decide)([^[:alnum:]_]|$)' \
    "$LEAN_EX/AmbassadorExchange" "$LEAN_EX/AmbassadorExchange.lean" >/dev/null; then
  record "Lean 4 ambassador exchange" "FAIL" "sorry/native_decide found"
else
  if (cd "$LEAN_EX" && lake build && bash mutation/run_mutation.sh) >"$OUT/lean-ex.log" 2>&1 \
    && npx tsx --test "$LEAN_EX/conformance/ambassador-exchange.conformance.ts" >>"$OUT/lean-ex.log" 2>&1; then
    record "Lean 4 ambassador exchange" "PASS" "exchange conservation; 0 sorry"
  else
    record "Lean 4 ambassador exchange" "FAIL" "see formal/.cache/out/lean-ex.log"
    tail -30 "$OUT/lean-ex.log" >&2 || true
  fi
fi

# ----- Live TypeScript -----
echo "verify-formal: live engine/server witnesses"
if npx tsx "$ROOT/formal/ts/live.ts" >"$OUT/live.log" 2>&1; then
  record "Live TS witnesses" "PASS" "engine, leaks, window bind, timer"
else
  record "Live TS witnesses" "FAIL" "see formal/.cache/out/live.log"
  tail -30 "$OUT/live.log" >&2 || true
fi

print_table
if [[ "$FAILED" -ne 0 ]]; then
  exit 1
fi
exit 0
