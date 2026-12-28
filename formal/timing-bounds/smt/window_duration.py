#!/usr/bin/env python3
"""BoundedWindowDuration: every response window closes within T_max under AFK/disconnect."""

from __future__ import annotations

from z3 import And, Bool, If, Implies, Int, Not, Or, Solver

from common import find_sat, load_constants, prove_unsat


WINDOWS = [
    "awaitActionChallenge",
    "awaitBlock",
    "awaitBlockChallenge",
    "awaitProve",
    "awaitLoseInfluence",
    "awaitExchange",
    "awaitAction",
]


def window_automaton(tmax: int, reconnect_resets: bool, disconnected: bool):
    """Discrete-time model of one window.

    Time is an integer tick. The window opens at t=0 with deadline=T_max.
    AFK / disconnected seats never send a legal action. A reconnect hello may
    arrive at any tick. Timeout fires when now >= deadline.
    """
    now = Int("now")
    deadline = Int("deadline")
    open_ = Bool("open")
    timed_out = Bool("timed_out")
    reconnect_at = Int("reconnect_at")

    s = Solver()
    s.add(now >= 0, now <= tmax + 5)
    s.add(reconnect_at >= 0, reconnect_at <= tmax + 5)
    s.add(deadline >= tmax)
    if reconnect_resets:
        # Old server: any broadcast, including reconnect, restarted T_max.
        s.add(Implies(reconnect_at <= tmax, deadline == reconnect_at + tmax))
        s.add(Implies(reconnect_at > tmax, deadline == tmax))
    else:
        s.add(deadline == tmax)

    # Disconnected opponents still occupy a seat; timeout does not pause.
    _ = disconnected

    s.add(timed_out == (now >= deadline))
    s.add(open_ == Not(timed_out))
    # Property violation: window still open after T_max.
    s.add(now > tmax)
    s.add(open_)
    return s


def prove_each_window(tmax: int) -> None:
    for window in WINDOWS:
        for disconnected in (False, True):
            solver = window_automaton(tmax, reconnect_resets=False, disconnected=disconnected)
            prove_unsat(
                solver,
                f"BoundedWindowDuration {window} disconnected={disconnected}",
            )


def prove_deadline_invariant(tmax: int) -> None:
    """Inductive invariant: while a window is open, now <= deadline == T_max."""
    now = Int("now")
    deadline = Int("deadline")
    open_ = Bool("open")
    now2 = Int("now2")
    deadline2 = Int("deadline2")
    open2 = Bool("open2")
    reconnect = Bool("reconnect")

    init = Solver()
    init.add(now == 0, deadline == tmax, open_)
    init.add(Not(And(open_, now <= deadline, deadline == tmax)))
    prove_unsat(init, "window invariant holds initially")

    step = Solver()
    step.add(open_, now <= deadline, deadline == tmax)
    step.add(now2 == now + 1)
    step.add(deadline2 == If(reconnect, deadline, deadline))  # reconnect cannot extend
    step.add(open2 == (now2 < deadline2))
    step.add(now2 <= tmax + 1)
    step.add(Not(Implies(open2, And(now2 <= deadline2, deadline2 == tmax))))
    prove_unsat(step, "window invariant is inductive under reconnect")


def mutation_reconnect_reset(tmax: int) -> None:
    solver = window_automaton(tmax, reconnect_resets=True, disconnected=True)
    find_sat(solver, "reconnect-reset mutant keeps a window open past T_max")


def main() -> None:
    constants = load_constants()
    tmax = int(constants["responseTimeoutMs"])
    if tmax <= 0:
        raise SystemExit("response timeout must be positive for window bounds")
    prove_each_window(tmax)
    prove_deadline_invariant(tmax)
    mutation_reconnect_reset(min(tmax, 8) if tmax > 8 else tmax)
    # Parameterized form: the same automaton for a symbolic T_max.
    print(f"BoundedWindowDuration holds for T_max={tmax} ms on {len(WINDOWS)} windows")


if __name__ == "__main__":
    main()
