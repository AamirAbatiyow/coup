#!/usr/bin/env bash
# Build a statically linked release binary and prove the link mode.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=SCRIPTDIR/lib.sh
source "${SCRIPT_DIR}/lib.sh"

need_cmd cargo
need_cmd rustc
need_cmd python3

discover_rust
log "Static release source=${RUST_SOURCE} dir=${RUST_MANIFEST_DIR}"

TARGET="${STATIC_TARGET:-x86_64-unknown-linux-musl}"
OUT_DIR="${REPO_ROOT}/dist/release"
mkdir -p "$OUT_DIR"

ensure_musl_target() {
  if rustup target list --installed | grep -qx "$TARGET"; then
    return 0
  fi
  if have_cmd rustup; then
    log "rustup target add ${TARGET}"
    rustup target add "$TARGET"
  else
    die "target ${TARGET} is not installed and rustup is unavailable"
  fi
}

ensure_musl_linker() {
  if have_cmd musl-gcc; then
    export CC_x86_64_unknown_linux_musl="${CC_x86_64_unknown_linux_musl:-musl-gcc}"
    export CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER="${CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER:-musl-gcc}"
    return 0
  fi
  die "musl-gcc is required for a static release binary (install musl-tools)"
}

is_static_binary() {
  local bin="$1"
  local file_out ldd_out
  file_out="$(file -b "$bin" || true)"
  if printf '%s\n' "$file_out" | grep -Eqi 'statically linked|static-pie linked'; then
    return 0
  fi
  if have_cmd ldd; then
    ldd_out="$(ldd "$bin" 2>&1 || true)"
    if printf '%s\n' "$ldd_out" | grep -Eqi 'not a dynamic executable|statically linked'; then
      return 0
    fi
  fi
  printf 'file: %s\n' "$file_out" >&2
  if [[ -n "${ldd_out:-}" ]]; then
    printf 'ldd: %s\n' "$ldd_out" >&2
  fi
  return 1
}

ensure_musl_target
ensure_musl_linker

cd "$RUST_MANIFEST_DIR"
log "cargo build --release --bins --target ${TARGET}"
cargo build --release --bins --target "$TARGET"

mapfile -t bins < <(find "target/${TARGET}/release" -maxdepth 1 -type f -executable ! -name '*.d' | sort)
# Drop bench helper from the published set; keep product/gate binaries.
published=()
for bin in "${bins[@]}"; do
  base="$(basename "$bin")"
  case "$base" in
    coup-bench|*-bench) continue ;;
  esac
  published+=("$bin")
done

[[ ${#published[@]} -gt 0 ]] || die "no release binaries produced under target/${TARGET}/release"

copied=0
for bin in "${published[@]}"; do
  base="$(basename "$bin")"
  dest="${OUT_DIR}/${base}-${TARGET}"
  cp -f "$bin" "$dest"
  chmod +x "$dest"
  if ! is_static_binary "$dest"; then
    die "${dest} is not statically linked"
  fi
  if have_cmd sha256sum; then
    sha256sum "$dest" | tee "${dest}.sha256"
  fi
  log "static binary ok: ${dest} ($(file -b "$dest"))"
  copied=$((copied + 1))
done

[[ "$copied" -gt 0 ]] || die "no binaries copied to ${OUT_DIR}"
log "Static release build passed (${copied} binaries)"
