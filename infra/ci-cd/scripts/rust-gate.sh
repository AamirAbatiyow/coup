#!/usr/bin/env bash
# Rust quality gate: fmt, clippy (-D warnings), release tests.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=SCRIPTDIR/lib.sh
source "${SCRIPT_DIR}/lib.sh"

need_cmd cargo
need_cmd rustc

discover_rust
log "Rust gate source=${RUST_SOURCE} dir=${RUST_MANIFEST_DIR}"

cd "$RUST_MANIFEST_DIR"

if have_cmd rustfmt || cargo fmt --version >/dev/null 2>&1; then
  log "cargo fmt --check"
  cargo fmt --check
else
  die "rustfmt is required (rustup component add rustfmt)"
fi

if cargo clippy --version >/dev/null 2>&1; then
  log "cargo clippy --all-targets -- -D warnings"
  cargo clippy --all-targets -- -D warnings
else
  die "clippy is required (rustup component add clippy)"
fi

log "cargo test --release"
cargo test --release

log "Rust gate passed (${RUST_SOURCE})"
