#!/usr/bin/env bash
# Inject five distinct engine bugs and prove proptest kills each one.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")" && pwd)"
cd "$ROOT"

MUTANTS=(
  "mutant-card-leak|card leak: projection reveals hidden influences"
  "mutant-coin-underflow|coin underflow: unpaid costs and wrapping steal"
  "mutant-skip-must-coup|skipped mandatory coup at 10 or more coins"
  "mutant-contessa-refund|wrong Contessa refund of the assassination fee"
  "mutant-wrong-turn|wrong turn advance: skip the next living player"
)

OUT_DIR="${ROOT}/target/mutation-proof"
mkdir -p "$OUT_DIR"
KILLED=0

echo "Mutation proof: injecting ${#MUTANTS[@]} engine bugs"
echo

for entry in "${MUTANTS[@]}"; do
  feature="${entry%%|*}"
  title="${entry#*|}"
  log="${OUT_DIR}/${feature}.log"
  echo "==> ${feature}: ${title}"
  set +e
  status=0
  : >"$log"
  for suite in hunters stateful scenarios; do
    PROPTEST_CASES="${MUTATION_CASES:-256}" cargo test --release -p coup-verify \
      --features "$feature" \
      --test "$suite" \
      -- --test-threads=1 --nocapture >>"$log" 2>&1
    suite_status=$?
    if [[ $suite_status -ne 0 ]]; then
      status=$suite_status
      break
    fi
  done
  set -e
  if [[ $status -eq 0 ]]; then
    echo "FAIL: proptest did not kill ${feature}"
    tail -40 "$log"
    exit 1
  fi
  if ! grep -E -q "minimal failing input|card leak|state divergence|engine accepted|engine rejected|reject-code divergence|legal-move divergence|engine invariant|FAILED" "$log"; then
    echo "FAIL: ${feature} failed without a recognizable counterexample"
    tail -40 "$log"
    exit 1
  fi
  echo "    killed"
  if grep -q "minimal failing input" "$log"; then
    echo "    shrunk counterexample:"
    awk '/minimal failing input/{flag=1} flag{print "      "$0} /successes:/{if(flag){exit}}' "$log" | head -40
  else
    echo "    counterexample excerpt:"
    grep -E "card leak|state divergence|engine accepted|engine rejected|panicked" "$log" | head -6 | sed 's/^/      /'
  fi
  KILLED=$((KILLED + 1))
  echo
done

if [[ $KILLED -ne 5 ]]; then
  echo "FAIL: killed ${KILLED}/5 mutants"
  exit 1
fi

echo "==> clean code: hunters, scenarios, stateful smoke"
cargo test --release -p coup-verify --test scenarios --test hunters --test stateful
echo
echo "==> clean code: 2000 differential sequences"
FV_ALLOW_SMALL=1 cargo run --release -p coup-verify --bin verify -- --cases 2000
echo
echo "Mutation proof complete: killed 5/5 mutants; clean code PASS"
