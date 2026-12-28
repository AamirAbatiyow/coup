#!/usr/bin/env bash
# Formal security-protocol verification for the Coup WebSocket server.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")" && pwd)"
REPO="$(cd "$ROOT/../.." && pwd)"
RESULTS="$ROOT/results"
mkdir -p "$RESULTS"
export PATH="$ROOT/.tools:$PATH"

cd "$REPO"

echo "== install prover =="
bash "$ROOT/install-prover.sh" | tee "$RESULTS/install.log"

if [[ ! -d "$REPO/node_modules" ]]; then
  npm ci
fi
npm run build -w @coup/engine >/dev/null

echo "== extract auth predicates from real sources =="
python3 "$ROOT/src/extract_auth.py" | tee "$RESULTS/extract.log"

echo "== source mutation proof =="
(
  cd "$ROOT/src"
  python3 source_mutation.py
) | tee "$RESULTS/source_mutation.log"

prove_with_proverif() {
  local model="$1"
  local out="$2"
  proverif "$model" >"$out" 2>&1
  if grep -q "Error:" "$out"; then
    echo "ProVerif failed on $model"
    cat "$out"
    return 1
  fi
}

require_all_true() {
  local out="$1"
  if grep -E "RESULT .* is false" "$out"; then
    echo "Honest model has a false query: $out"
    return 1
  fi
  if ! grep -q "RESULT .* is true" "$out"; then
    echo "Honest model produced no RESULT lines: $out"
    return 1
  fi
}

require_attack() {
  local out="$1"
  if ! grep -E "RESULT .* is false" "$out" >/dev/null; then
    echo "Mutant was not caught: $out"
    cat "$out"
    return 1
  fi
}

PROVER="none"
if command -v proverif >/dev/null 2>&1; then
  PROVER="proverif"
  echo "== ProVerif honest model =="
  prove_with_proverif "$ROOT/models/coup_auth.pv" "$RESULTS/proverif_honest.out"
  require_all_true "$RESULTS/proverif_honest.out"
  grep RESULT "$RESULTS/proverif_honest.out" | tee "$RESULTS/proverif_honest.results"

  echo "== ProVerif mutation proofs =="
  for mutant in \
    coup_auth_mutant_trust_claimed_id.pv \
    coup_auth_mutant_no_token_check.pv \
    coup_auth_mutant_spectator_acts.pv \
    coup_auth_mutant_broadcast_token.pv \
    coup_auth_mutant_cross_room.pv
  do
    prove_with_proverif "$ROOT/models/$mutant" "$RESULTS/${mutant%.pv}.out"
    require_attack "$RESULTS/${mutant%.pv}.out"
    echo "CAUGHT $mutant"
    grep RESULT "$RESULTS/${mutant%.pv}.out"
  done

  echo "== ProVerif cleartext transport model =="
  prove_with_proverif "$ROOT/models/coup_auth_cleartext.pv" "$RESULTS/proverif_cleartext.out"
  require_attack "$RESULTS/proverif_cleartext.out"
  grep RESULT "$RESULTS/proverif_cleartext.out" | tee "$RESULTS/proverif_cleartext.results"
else
  echo "ProVerif not available; requiring Z3 fallback"
fi

echo "== Z3 symbolic Dolev-Yao verifier =="
python3 "$ROOT/src/dy_z3.py" | tee "$RESULTS/z3.log"

echo "== live adversarial WebSocket tests =="
npx tsx "$ROOT/test/adversarial.ts" | tee "$RESULTS/adversarial.log"

{
  echo "prover=$PROVER"
  echo "extract=pass"
  echo "source_mutation=pass"
  echo "z3=pass"
  echo "adversarial=pass"
  if [[ "$PROVER" == "proverif" ]]; then
    echo "proverif_honest=pass"
    echo "proverif_mutation=pass"
    echo "proverif_cleartext_token_leak=observed"
  fi
} | tee "$RESULTS/summary.txt"

echo "FORMAL SECURITY PROTOCOL SUITE PASS"
