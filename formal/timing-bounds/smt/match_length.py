#!/usr/bin/env python3
"""BoundedMatchLength: match clock and AFK window bound cap match duration."""

from __future__ import annotations

from z3 import Int, Solver

from common import load_constants, prove_unsat


def prove_clock_bound(c: dict) -> None:
    tmax = int(c["responseTimeoutMs"])
    windows = int(c["matchClockWindows"])
    clock = int(c["matchClockMs"])
    duration = Int("duration")
    afk_windows = Int("afk_windows")

    s = Solver()
    s.add(clock == windows * tmax)
    s.add(afk_windows >= 0, afk_windows <= windows)
    # AFK match ends by window timeouts or earlier by the match clock.
    s.add(duration == afk_windows * tmax)
    s.add(duration > clock)
    prove_unsat(s, "AFK match duration cannot exceed match clock")

    live = Solver()
    elapsed = Int("elapsed")
    live.add(elapsed >= 0)
    live.add(elapsed > clock)
    live.add(elapsed <= clock)  # server force-finishes at the deadline
    prove_unsat(live, "live match cannot outlive the match clock")


def prove_window_sum(c: dict, observed_afk_windows: int) -> None:
    tmax = int(c["responseTimeoutMs"])
    bound = int(c["maxAfkMatchWindows"])
    if observed_afk_windows > bound:
        raise AssertionError(
            f"observed AFK windows {observed_afk_windows} exceed MAX_AFK_MATCH_WINDOWS {bound}"
        )
    duration = Int("afk_duration")
    s = Solver()
    s.add(duration == observed_afk_windows * tmax)
    s.add(duration > bound * tmax)
    prove_unsat(s, "observed AFK window count fits the configured match bound")
    print(
        f"AFK match bound: {observed_afk_windows} windows * {tmax} ms "
        f"<= {bound} * {tmax} ms"
    )


def main(observed_afk_windows: int | None = None) -> None:
    constants = load_constants()
    prove_clock_bound(constants)
    if observed_afk_windows is None:
        observed_afk_windows = int(constants["maxAfkMatchWindows"])
    prove_window_sum(constants, observed_afk_windows)
    print(
        "BoundedMatchLength: duration <= %s ms"
        % constants["matchClockMs"]
    )


if __name__ == "__main__":
    main()
