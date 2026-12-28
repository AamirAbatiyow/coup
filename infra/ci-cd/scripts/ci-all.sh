#!/usr/bin/env bash
# Run the full local CI/CD gate set.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=SCRIPTDIR/lib.sh
source "${SCRIPT_DIR}/lib.sh"

bash "${SCRIPT_DIR}/validate-pipeline.sh"
bash "${SCRIPT_DIR}/rust-gate.sh"
bash "${SCRIPT_DIR}/web-gate.sh"
bash "${SCRIPT_DIR}/release-static.sh"
bash "${SCRIPT_DIR}/bench-regression.sh"
log "all CI gates passed"
