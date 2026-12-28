#!/usr/bin/env bash
# Validate workflow YAML, shell scripts, and the CI contract itself.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=SCRIPTDIR/lib.sh
source "${SCRIPT_DIR}/lib.sh"

need_cmd python3
need_cmd bash

fail=0
note_fail() {
  printf 'FAIL: %s\n' "$*" >&2
  fail=1
}

require_file() {
  local path="$1"
  if [[ ! -e "$path" ]]; then
    note_fail "missing required file: $path"
  fi
}

log "checking required pipeline files"
require_file "${REPO_ROOT}/.github/workflows/ci.yml"
require_file "${REPO_ROOT}/.github/workflows/release.yml"
require_file "${REPO_ROOT}/Makefile"
require_file "${REPO_ROOT}/justfile"
require_file "${SCRIPT_DIR}/rust-gate.sh"
require_file "${SCRIPT_DIR}/web-gate.sh"
require_file "${SCRIPT_DIR}/release-static.sh"
require_file "${SCRIPT_DIR}/bench-regression.sh"
require_file "${SCRIPT_DIR}/bench_regression.py"
require_file "${CI_CD_DIR}/baselines/bench-baseline.json"
require_file "${CI_CD_DIR}/substrate/rust/Cargo.toml"
require_file "${CI_CD_DIR}/substrate/web/package.json"

log "parsing workflow YAML"
python3 - "${REPO_ROOT}/.github/workflows" <<'PY' || fail=1
import pathlib, sys
try:
    import yaml
except ImportError:
    print("FAIL: PyYAML is required to parse workflow files", file=sys.stderr)
    sys.exit(1)

root = pathlib.Path(sys.argv[1])
files = sorted(root.glob("*.yml")) + sorted(root.glob("*.yaml"))
if not files:
    print(f"FAIL: no workflow YAML under {root}", file=sys.stderr)
    sys.exit(1)

required_ci_needles = [
    "cargo fmt --check",
    "cargo clippy --all-targets -- -D warnings",
    "cargo test --release",
    "npm run typecheck",
    "npm test",
]
# The workflow may call scripts rather than inline the commands.
# Accept either the literal command or the gate script that encodes it.
script_needles = [
    "infra/ci-cd/scripts/rust-gate.sh",
    "infra/ci-cd/scripts/web-gate.sh",
    "infra/ci-cd/scripts/release-static.sh",
    "infra/ci-cd/scripts/bench-regression.sh",
    "infra/ci-cd/scripts/validate-pipeline.sh",
]

errors = 0
ci_text = ""
for path in files:
    text = path.read_text(encoding="utf-8")
    try:
        data = yaml.safe_load(text)
    except yaml.YAMLError as exc:
        print(f"FAIL: {path}: invalid YAML: {exc}", file=sys.stderr)
        errors += 1
        continue
    if not isinstance(data, dict):
        print(f"FAIL: {path}: workflow root must be a mapping", file=sys.stderr)
        errors += 1
        continue
    # PyYAML parses the GitHub `on:` key as boolean True.
    if "on" not in data and True not in data:
        print(f"FAIL: {path}: missing on: trigger", file=sys.stderr)
        errors += 1
    if "jobs" not in data or not isinstance(data["jobs"], dict) or not data["jobs"]:
        print(f"FAIL: {path}: missing jobs", file=sys.stderr)
        errors += 1
    print(f"yaml ok: {path}")
    if path.name == "ci.yml":
        ci_text = text

if ci_text:
    for needle in script_needles:
        if needle not in ci_text:
            print(f"FAIL: ci.yml must invoke {needle}", file=sys.stderr)
            errors += 1
    # Contract commands live in the gate scripts; confirm those scripts still
    # contain the required invocations so the lesson stays encoded.
    scripts_dir = root.parent.parent / "infra" / "ci-cd" / "scripts"
    rust = (scripts_dir / "rust-gate.sh").read_text(encoding="utf-8")
    web = (scripts_dir / "web-gate.sh").read_text(encoding="utf-8")
    blob = rust + "\n" + web
    for needle in required_ci_needles:
        if needle not in blob:
            print(f"FAIL: gate scripts missing required command: {needle}", file=sys.stderr)
            errors += 1

sys.exit(1 if errors else 0)
PY

log "bash -n on pipeline scripts"
while IFS= read -r -d '' script; do
  if ! bash -n "$script"; then
    note_fail "bash -n failed: $script"
  else
    printf 'bash -n ok: %s\n' "$script"
  fi
done < <(find "$SCRIPT_DIR" -type f -name '*.sh' -print0)

if have_cmd shellcheck; then
  log "shellcheck"
  if ! shellcheck -x -P "${SCRIPT_DIR}" -S warning "${SCRIPT_DIR}"/*.sh; then
    note_fail "shellcheck reported issues"
  fi
else
  warn "shellcheck not installed; skipped"
fi

if have_cmd actionlint; then
  log "actionlint"
  if ! (cd "$REPO_ROOT" && actionlint -no-color); then
    note_fail "actionlint reported issues"
  fi
else
  warn "actionlint not installed; skipped"
fi

if have_cmd make; then
  log "make -n ci"
  if ! (cd "$REPO_ROOT" && make -n ci >/dev/null); then
    note_fail "make -n ci failed"
  fi
fi

if have_cmd just; then
  log "just --list"
  if ! (cd "$REPO_ROOT" && just --list >/dev/null); then
    note_fail "just --list failed"
  fi
else
  warn "just not installed; skipped"
fi

log "python compile bench_regression.py"
if ! python3 -m py_compile "${SCRIPT_DIR}/bench_regression.py"; then
  note_fail "bench_regression.py failed to compile"
fi

log "discovery self-check"
# shellcheck source=SCRIPTDIR/lib.sh
source "${SCRIPT_DIR}/lib.sh"
discover_rust
discover_web
printf 'discovered rust=%s (%s)\n' "$RUST_MANIFEST_DIR" "$RUST_SOURCE"
printf 'discovered web=%s (%s)\n' "$WEB_PACKAGE_DIR" "$WEB_SOURCE"
[[ -f "${RUST_MANIFEST_DIR}/Cargo.toml" ]] || note_fail "discovered rust dir has no Cargo.toml"
[[ -f "${WEB_PACKAGE_DIR}/package.json" ]] || note_fail "discovered web dir has no package.json"

if [[ "$fail" -ne 0 ]]; then
  die "pipeline validation failed"
fi

log "pipeline validation passed"
