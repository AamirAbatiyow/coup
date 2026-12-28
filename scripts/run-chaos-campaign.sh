#!/usr/bin/env bash
# Rerunnable chaos campaign lever. Prints exact metrics from a real proxied run.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
SEED="${1:-14}"
cargo run --release -p coup-chaos -- campaign --seed "$SEED"
