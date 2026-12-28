#!/usr/bin/env python3
"""NoTimerRace: a late action and timer expiry resolve atomically."""

from __future__ import annotations

from z3 import And, Bool, If, Int, Not, Or, Solver

from common import load_constants, prove_unsat


def race_model(check_version: bool):
    """Two queued events for window version V: client action and timeout.

    The room queue serializes them. Exactly one of the two orders is taken.
    """
    version = Int("version")
    scheduled = Int("scheduled")
    action_first = Bool("action_first")
    action_applied = Bool("action_applied")
    timeout_applied = Bool("timeout_applied")
    stale_timeout = Bool("stale_timeout")

    s = Solver()
    s.add(version == 1, scheduled == 1)

    # Order 1: action then timeout. Order 2: timeout then action.
    action_ok_first = Bool("action_ok_first")
    timeout_ok_second = Bool("timeout_ok_second")
    timeout_ok_first = Bool("timeout_ok_first")
    action_ok_second = Bool("action_ok_second")

    s.add(action_ok_first == True)
    if check_version:
        # After the action, version becomes 2, so the scheduled timeout is stale.
        s.add(timeout_ok_second == False)
    else:
        # Mutant: timeout ignores version and auto-plays the *next* window.
        s.add(timeout_ok_second == True)

    s.add(timeout_ok_first == True)
    # After timeout wins, the late action sees a new phase; engine rejects it
    # or it is a different decision. For the scheduled window it does not apply.
    s.add(action_ok_second == False)

    s.add(action_applied == If(action_first, action_ok_first, action_ok_second))
    s.add(timeout_applied == If(action_first, timeout_ok_second, timeout_ok_first))
    s.add(stale_timeout == And(action_first, timeout_applied))

    # Violation: both mutate the scheduled window, or a stale timeout fires.
    s.add(Or(And(action_applied, timeout_applied), stale_timeout))
    return s


def prove_serialized_mutex() -> None:
    action_applied = Bool("action_applied")
    timeout_applied = Bool("timeout_applied")
    action_first = Bool("action_first")
    s = Solver()
    s.add(action_applied == action_first)
    s.add(timeout_applied == Not(action_first))
    s.add(And(action_applied, timeout_applied))
    prove_unsat(s, "serialized queue never applies action and timeout together")


def main() -> None:
    load_constants()
    prove_serialized_mutex()
    prove_unsat(race_model(check_version=True), "NoTimerRace clean phase-version design")
    print("NoTimerRace holds: late action XOR timeout, never both")


if __name__ == "__main__":
    main()
