#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
SUITE="$ROOT/formal/assassinate-edgecases"
TOOLS="$SUITE/tools"
TLA_DIR="$SUITE/tla"
LEAN_DIR="$SUITE/lean"
JAR="$TOOLS/tla2tools.jar"
TLA_URL="https://github.com/tlaplus/tlaplus/releases/download/v1.8.0/tla2tools.jar"
TLA_SHA1="125b1b2e65ce3d6568a7a0d4b6305f3b64ecd23b"

mkdir -p "$TOOLS"

need_cmd() {
  if ! command -v "$1" >/dev/null 2>&1; then
    echo "missing required command: $1" >&2
    exit 1
  fi
}

need_cmd java
need_cmd node
need_cmd npm
need_cmd curl
need_cmd sha1sum

if [[ ! -f "$JAR" ]]; then
  echo "Downloading tla2tools.jar v1.8.0"
  curl -fsSL -o "$JAR" "$TLA_URL"
fi
echo "$TLA_SHA1  $JAR" | sha1sum -c -

if ! command -v lake >/dev/null 2>&1; then
  if [[ -x "$HOME/.elan/bin/lake" ]]; then
    export PATH="$HOME/.elan/bin:$PATH"
  else
    echo "Installing Lean via elan"
    curl -sSf https://raw.githubusercontent.com/leanprover/elan/master/elan-init.sh | sh -s -- -y --default-toolchain none --no-modify-path
    export PATH="$HOME/.elan/bin:$PATH"
  fi
fi
need_cmd lake
need_cmd lean

if [[ ! -d "$ROOT/node_modules" ]]; then
  (cd "$ROOT" && npm ci)
fi
(cd "$ROOT" && npm run build -w @coup/engine)

run_tlc() {
  local cfg="$1"
  echo "TLC $cfg"
  java -XX:+UseParallelGC -jar "$JAR" -config "$cfg" -workers 2 AssassinateEdge.tla
}

expect_tlc_fail() {
  local cfg="$1"
  echo "TLC mutant $cfg (must fail)"
  set +e
  java -XX:+UseParallelGC -jar "$JAR" -config "$cfg" -workers 2 AssassinateEdge.tla >"$TOOLS/$cfg.out" 2>&1
  local code=$?
  set -e
  if [[ $code -eq 0 ]]; then
    echo "mutant $cfg was not detected" >&2
    cat "$TOOLS/$cfg.out" >&2
    exit 1
  fi
  echo "mutant $cfg rejected (exit $code)"
}

(
  cd "$TLA_DIR"
  rm -rf states *_TTrace_* 2>/dev/null || true
  for cfg in Safety.cfg EC1.cfg EC2.cfg EC3.cfg EC4A.cfg EC4B.cfg EC5A.cfg EC5B.cfg EC6.cfg; do
    run_tlc "$cfg"
  done
  for cfg in MutantRefundOnContessa.cfg MutantRefundOnProvenContessa.cfg MutantDeadPrompt.cfg MutantSkipSecondHit.cfg MutantNoRefund.cfg; do
    expect_tlc_fail "$cfg"
  done
  rm -rf states *_TTrace_* 2>/dev/null || true
)

echo "Lean build + axiom audit"
(
  cd "$LEAN_DIR"
  lake build
  if grep -R --include='*.lean' -nE '\bsorry\b|^[[:space:]]*axiom[[:space:]]' AssassinateEdge AssassinateEdge.lean; then
    echo "Lean sources contain sorry or a custom axiom" >&2
    exit 1
  fi
  lake env lean AssassinateEdge/Audit.lean >"$TOOLS/lean-axioms.txt"
  if grep -E 'sorryAx|ofReduceBool|trustCompiler' "$TOOLS/lean-axioms.txt"; then
    echo "Lean proofs depend on forbidden axioms" >&2
    exit 1
  fi
  if grep -E 'depends on axioms:.*\[' "$TOOLS/lean-axioms.txt" | grep -vE 'propext|Classical.choice|Quot.sound'; then
    echo "Lean proofs depend on a non-standard axiom" >&2
    cat "$TOOLS/lean-axioms.txt" >&2
    exit 1
  fi
)

echo "TypeScript conformance against the real engine"
(cd "$ROOT" && npx tsx "$SUITE/ts/conformance.ts")

echo "Mutation tests against copies of the real engine"
(cd "$ROOT" && npx tsx "$SUITE/ts/mutation.ts")

echo "assassinate-edgecases suite passed"
