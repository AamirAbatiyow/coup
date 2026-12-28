#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"

if [[ ! -d node_modules ]]; then
  npm ci
fi

npm run build -w @coup/engine
npx tsc --noEmit -p formal/ts-modelcheck/tsconfig.json

export FC_ENGINE_RUNS="${FC_ENGINE_RUNS:-1000}"
export FC_ENGINE_COMMANDS="${FC_ENGINE_COMMANDS:-40}"
export FC_SERVER_RUNS="${FC_SERVER_RUNS:-40}"
export FC_SERVER_COMMANDS="${FC_SERVER_COMMANDS:-20}"

npx tsx formal/ts-modelcheck/modelcheck.ts
npx tsx formal/ts-modelcheck/verify-mutants.ts
