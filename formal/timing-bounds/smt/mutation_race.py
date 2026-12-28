#!/usr/bin/env python3
"""Mutation proof: removing atomic phase-version checking yields a timer/action race."""

from __future__ import annotations

from z3 import And, Bool, If, Int, Not, Solver

from common import find_sat, prove_unsat
from timer_race import race_model


def mutant_counterexample() -> None:
    model = find_sat(
        race_model(check_version=False),
        "mutant without phase-version check admits action+stale timeout",
    )
    action_first = model[Bool("action_first")]
    action_applied = model[Bool("action_applied")]
    timeout_applied = model[Bool("timeout_applied")]
    if str(action_first) != "True":
        raise AssertionError("counterexample should schedule the client action first")
    if str(action_applied) != "True" or str(timeout_applied) != "True":
        raise AssertionError("counterexample must apply both action and timeout")


def clean_zero_errors() -> None:
    prove_unsat(race_model(check_version=True), "clean design has 0 timer-race errors")


def symbolic_versions() -> None:
    version = Int("version")
    scheduled = Int("scheduled")
    mutant = Bool("mutant")
    action_applied = Bool("action_applied")
    timeout_applied = Bool("timeout_applied")
    s = Solver()
    s.add(version == 2, scheduled == 1)  # action already advanced the window
    s.add(action_applied)
    s.add(timeout_applied == If(mutant, True, scheduled == version))
    s.add(mutant)
    s.add(And(action_applied, timeout_applied))
    find_sat(s, "symbolic mutant: stale timeout still applies after version bump")

    clean = Solver()
    clean.add(version == 2, scheduled == 1, action_applied)
    clean.add(timeout_applied == (scheduled == version))
    clean.add(And(action_applied, timeout_applied))
    prove_unsat(clean, "symbolic clean: stale timeout cannot apply after version bump")


def main() -> None:
    mutant_counterexample()
    symbolic_versions()
    clean_zero_errors()
    print("Mutation proof: verifier catches the race iff phase-version checking is removed")


if __name__ == "__main__":
    main()
