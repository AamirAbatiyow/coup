#!/usr/bin/env bash
# Prove the performance gate trips and the happy-path gates run.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=SCRIPTDIR/lib.sh
source "${SCRIPT_DIR}/lib.sh"

log "self-test: validate pipeline files"
bash "${SCRIPT_DIR}/validate-pipeline.sh"

log "self-test: rust gate"
bash "${SCRIPT_DIR}/rust-gate.sh"

log "self-test: web gate"
bash "${SCRIPT_DIR}/web-gate.sh"

log "self-test: static release binary"
bash "${SCRIPT_DIR}/release-static.sh"

log "self-test: bench regression + fake-baseline tripwire"
bash "${SCRIPT_DIR}/bench-regression.sh" --self-test

log "self-test passed"
