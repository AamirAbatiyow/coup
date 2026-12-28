#!/usr/bin/env bash
# Automated benchmark regression check.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=SCRIPTDIR/lib.sh
source "${SCRIPT_DIR}/lib.sh"

need_cmd python3
need_cmd cargo

log "benchmark regression check"
python3 "${SCRIPT_DIR}/bench_regression.py" "$@"
