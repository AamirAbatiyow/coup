#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
OUT="${1:-bench-out}"
ROOMS="${ROOMS:-1000}"
PLAYERS="${PLAYERS:-4}"
SECONDS_LOAD="${SECONDS_LOAD:-12}"
mkdir -p "$OUT"
cargo build --release -p coup-server -p coup-bench
BIN_SERVER="$ROOT/target/release/coup-server"
BIN_BENCH="$ROOT/target/release/coup-bench"

echo "host nproc=$(nproc) loadavg=$(cut -d' ' -f1-3 /proc/loadavg) rustc=$(rustc --version)"
"$BIN_BENCH" codec --iters 20000 | tee "$OUT/codec.json"

run_side() {
  local name="$1" lock="$2" codec="$3"
  local dir="$OUT/$name"
  mkdir -p "$dir"
  for i in 1 2 3 4 5; do
    echo "== $name run $i lock=$lock codec=$codec rooms=$ROOMS =="
    "$BIN_BENCH" load \
      --rooms "$ROOMS" --players "$PLAYERS" --seconds "$SECONDS_LOAD" \
      --lock "$lock" --codec "$codec" --server-bin "$BIN_SERVER" \
      | tee "$dir/load-$i.json"
  done
  "$BIN_BENCH" ping --clients $((ROOMS * PLAYERS)) --seconds 5 \
    --lock "$lock" --codec "$codec" --server-bin "$BIN_SERVER" \
    | tee "$dir/ping.json"
  "$BIN_BENCH" mem --rooms "$ROOMS" --players "$PLAYERS" \
    --lock "$lock" --codec "$codec" --server-bin "$BIN_SERVER" \
    | tee "$dir/mem.json"
  "$BIN_BENCH" soak --rooms 250 --players "$PLAYERS" --seconds 20 \
    --lock "$lock" --codec "$codec" --server-bin "$BIN_SERVER" \
    | tee "$dir/soak.json"
}

run_side baseline global json
run_side tuned per-room bin
echo "wrote $OUT"
