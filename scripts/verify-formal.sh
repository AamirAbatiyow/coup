#!/usr/bin/env bash
# One-command formal verification for Coup.
# Runs TLC on the TLA+ models, then live TypeScript checks against the real engine.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

TLA_JAR="$ROOT/formal/vendor/tla2tools.jar"
TLA_SHA256="660e7b331afbf57249801377f8352d12d953c838bf94e1dedd6b4c42bc6766c8"
TLA_URL="https://github.com/tlaplus/tlaplus/releases/download/v1.8.0/tla2tools.jar"

die() {
  echo "verify-formal: $*" >&2
  exit 1
}

need_cmd() {
  command -v "$1" >/dev/null 2>&1 || die "missing required command: $1"
}

install_java_if_needed() {
  if command -v java >/dev/null 2>&1; then
    return
  fi
  if command -v apt-get >/dev/null 2>&1; then
    echo "verify-formal: installing OpenJDK 21"
    if command -v sudo >/dev/null 2>&1; then
      sudo apt-get update -y
      sudo DEBIAN_FRONTEND=noninteractive apt-get install -y openjdk-21-jre-headless
    else
      apt-get update -y
      DEBIAN_FRONTEND=noninteractive apt-get install -y openjdk-21-jre-headless
    fi
  fi
  command -v java >/dev/null 2>&1 || die "Java is required to run TLC"
}

ensure_tla_jar() {
  mkdir -p "$ROOT/formal/vendor"
  if [[ ! -f "$TLA_JAR" ]]; then
    echo "verify-formal: downloading tla2tools.jar v1.8.0"
    need_cmd curl
    curl -fsSL -o "$TLA_JAR" "$TLA_URL"
  fi
  local actual
  actual="$(sha256sum "$TLA_JAR" | awk '{print $1}')"
  if [[ "$actual" != "$TLA_SHA256" ]]; then
    die "tla2tools.jar checksum mismatch: got $actual"
  fi
}

run_tlc() {
  local module="$1"
  local spec="$ROOT/formal/tla/${module}.tla"
  local cfg="$ROOT/formal/tla/${module}.cfg"
  local meta
  meta="$(mktemp -d "/tmp/coup-tlc-${module}.XXXXXX")"
  echo "verify-formal: TLC $module"
  if ! java -XX:+UseParallelGC -jar "$TLA_JAR" \
      -workers 2 \
      -deadlock \
      -config "$cfg" \
      -metadir "$meta" \
      "$spec"; then
    rm -rf "$meta"
    die "TLC failed for $module"
  fi
  rm -rf "$meta"
}

need_cmd node
need_cmd npm
need_cmd sha256sum
install_java_if_needed
ensure_tla_jar

if [[ ! -d "$ROOT/node_modules" ]]; then
  echo "verify-formal: installing npm dependencies"
  npm ci
fi

run_tlc ChallengeBlockRace
run_tlc MustCoup
run_tlc AssassinateDoubleLoss
run_tlc CardConservation
run_tlc HiddenInfo

echo "verify-formal: building @coup/engine"
npm run build -w @coup/engine >/dev/null

echo "verify-formal: live TypeScript conformance"
npx tsx "$ROOT/formal/ts/conformance.ts"

echo "verify-formal: all checks passed"
