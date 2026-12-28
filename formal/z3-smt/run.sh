#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO="$(cd "$ROOT/../.." && pwd)"

cd "$REPO"

if ! python3 -c "import z3" >/dev/null 2>&1; then
  python3 -m pip install --user z3-solver || python3 -m pip install --break-system-packages z3-solver
fi

python3 -c "import z3; print('z3', z3.get_version_string())"

if [[ ! -d "$REPO/node_modules" ]]; then
  npm ci
fi

export PYTHONUNBUFFERED=1
python3 "$ROOT/run_all.py"
