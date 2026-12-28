"""Shared helpers for the timing-bounds Z3 proofs."""

from __future__ import annotations

import json
from pathlib import Path

from z3 import Solver, sat, unsat

ROOT = Path(__file__).resolve().parents[1]


def load_constants() -> dict:
    path = ROOT / "constants.json"
    if not path.exists():
        raise SystemExit("constants.json missing; run extract_constants.py first")
    return json.loads(path.read_text())


def prove_unsat(solver: Solver, label: str) -> None:
    result = solver.check()
    if result != unsat:
        model = solver.model() if result == sat else None
        raise AssertionError(f"{label}: expected unsat, got {result}; model={model}")
    print(f"UNSAT  {label}")


def find_sat(solver: Solver, label: str):
    result = solver.check()
    if result != sat:
        raise AssertionError(f"{label}: expected sat counterexample, got {result}")
    model = solver.model()
    print(f"SAT    {label}")
    print(model)
    return model
