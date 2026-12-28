#!/usr/bin/env bash
# Node/TS quality gate: typecheck + test.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=SCRIPTDIR/lib.sh
source "${SCRIPT_DIR}/lib.sh"

need_cmd node
need_cmd npm
need_cmd python3

discover_web
log "Web gate source=${WEB_SOURCE} dir=${WEB_PACKAGE_DIR}"

package_json="${WEB_PACKAGE_DIR}/package.json"
[[ -f "$package_json" ]] || die "missing ${package_json}"

json_script_present "$package_json" typecheck \
  || die "${package_json} must define scripts.typecheck (CI contract: npm run typecheck)"
json_script_present "$package_json" test \
  || die "${package_json} must define scripts.test (CI contract: npm test)"

npm_install_deps "$WEB_PACKAGE_DIR"

log "npm run typecheck"
(cd "$WEB_PACKAGE_DIR" && npm run typecheck)

log "npm test"
(cd "$WEB_PACKAGE_DIR" && npm test)

log "Web gate passed (${WEB_SOURCE})"
