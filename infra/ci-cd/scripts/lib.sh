#!/usr/bin/env bash
# Shared helpers for the Coup CI/CD gates.
# Source this file; do not execute it.

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  echo "error: lib.sh must be sourced" >&2
  exit 1
fi

set -euo pipefail

_ci_scripts_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
CI_CD_DIR="$(cd "${_ci_scripts_dir}/.." && pwd)"
REPO_ROOT="$(cd "${CI_CD_DIR}/../.." && pwd)"

log() {
  printf '==> %s\n' "$*"
}

warn() {
  printf 'warning: %s\n' "$*" >&2
}

die() {
  printf 'error: %s\n' "$*" >&2
  exit 1
}

need_cmd() {
  command -v "$1" >/dev/null 2>&1 || die "missing required command: $1"
}

have_cmd() {
  command -v "$1" >/dev/null 2>&1
}

# Discover the Rust crate/workspace the gates should run against.
# Prefer a real project manifest; fall back to the CI substrate so this
# pipeline stays green on an otherwise empty tree.
discover_rust() {
  local candidate
  for candidate in \
    "${REPO_ROOT}/Cargo.toml" \
    "${REPO_ROOT}/rust/Cargo.toml" \
    "${REPO_ROOT}/server/Cargo.toml" \
    "${REPO_ROOT}/backend/Cargo.toml"
  do
    if [[ -f "$candidate" ]]; then
      RUST_MANIFEST_DIR="$(dirname "$candidate")"
      RUST_SOURCE="project"
      export RUST_MANIFEST_DIR RUST_SOURCE
      return 0
    fi
  done

  local substrate="${CI_CD_DIR}/substrate/rust/Cargo.toml"
  [[ -f "$substrate" ]] || die "no Cargo.toml found and CI substrate is missing"
  RUST_MANIFEST_DIR="${CI_CD_DIR}/substrate/rust"
  RUST_SOURCE="substrate"
  export RUST_MANIFEST_DIR RUST_SOURCE
}

# Discover the Node/TS package. A real package.json always wins so later
# game PRs are gated without editing these scripts.
discover_web() {
  local candidate
  for candidate in \
    "${REPO_ROOT}/package.json" \
    "${REPO_ROOT}/web/package.json" \
    "${REPO_ROOT}/client/package.json" \
    "${REPO_ROOT}/frontend/package.json"
  do
    if [[ -f "$candidate" ]]; then
      WEB_PACKAGE_DIR="$(dirname "$candidate")"
      WEB_SOURCE="project"
      export WEB_PACKAGE_DIR WEB_SOURCE
      return 0
    fi
  done

  local substrate="${CI_CD_DIR}/substrate/web/package.json"
  [[ -f "$substrate" ]] || die "no package.json found and CI substrate is missing"
  WEB_PACKAGE_DIR="${CI_CD_DIR}/substrate/web"
  WEB_SOURCE="substrate"
  export WEB_PACKAGE_DIR WEB_SOURCE
}

json_script_present() {
  local package_json="$1"
  local script_name="$2"
  python3 - "$package_json" "$script_name" <<'PY'
import json, sys
path, name = sys.argv[1], sys.argv[2]
with open(path, encoding="utf-8") as fh:
    data = json.load(fh)
scripts = data.get("scripts") or {}
sys.exit(0 if name in scripts and str(scripts[name]).strip() else 1)
PY
}

npm_install_deps() {
  local dir="$1"
  need_cmd npm
  if [[ -f "${dir}/package-lock.json" ]]; then
    log "npm ci (${dir})"
    (cd "$dir" && npm ci)
  else
    log "npm install (${dir}) — no lockfile"
    (cd "$dir" && npm install)
  fi
}
