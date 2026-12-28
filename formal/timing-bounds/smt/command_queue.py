#!/usr/bin/env python3
"""BoundedCommandQueue: token-bucket + queue cap keep per-room memory bounded."""

from __future__ import annotations

from z3 import And, If, Int, Not, Solver

from common import load_constants, prove_unsat


def memory_inv(pending, tokens, processed, log_lines, seats, spectators, c):
    return And(
        pending >= 0,
        pending <= c["maxPendingTasks"],
        tokens >= 0,
        tokens <= c["rateBucketCapacity"],
        processed >= 0,
        processed <= c["maxProcessedCommands"],
        log_lines >= 0,
        log_lines <= c["maxLogLines"],
        seats >= 1,
        seats <= c["maxSeats"],
        spectators >= 0,
        spectators <= c["maxSpectators"],
    )


def prove_inductive(c: dict) -> None:
    pending = Int("pending")
    tokens = Int("tokens")
    processed = Int("processed")
    log_lines = Int("log")
    seats = Int("seats")
    spectators = Int("spectators")

    init = Solver()
    init.add(
        pending == 0,
        tokens == c["rateBucketCapacity"],
        processed == 0,
        log_lines == 0,
        seats == 1,
        spectators == 0,
    )
    init.add(Not(memory_inv(pending, tokens, processed, log_lines, seats, spectators, c)))
    prove_unsat(init, "queue/memory invariant holds initially")

    pending2 = Int("pending2")
    tokens2 = Int("tokens2")
    processed2 = Int("processed2")
    log2 = Int("log2")
    seats2 = Int("seats2")
    spectators2 = Int("spectators2")
    flood = Int("flood")
    accepted = Int("accepted")
    remaining = Int("remaining")

    step = Solver()
    step.add(memory_inv(pending, tokens, processed, log_lines, seats, spectators, c))
    step.add(flood >= 0)
    step.add(remaining == c["maxPendingTasks"] - pending)
    step.add(accepted >= 0)
    step.add(accepted <= flood)
    step.add(accepted <= tokens)
    step.add(accepted <= remaining)
    step.add(pending2 == pending + accepted - If(pending + accepted > 0, 1, 0))
    step.add(tokens2 == tokens - accepted)
    step.add(
        processed2
        == If(
            processed + accepted > c["maxProcessedCommands"],
            c["maxProcessedCommands"],
            processed + accepted,
        )
    )
    step.add(log2 == If(log_lines + 1 > c["maxLogLines"], c["maxLogLines"], log_lines + 1))
    step.add(seats2 == seats, spectators2 == spectators)
    step.add(Not(memory_inv(pending2, tokens2, processed2, log2, seats2, spectators2, c)))
    prove_unsat(step, "queue/memory invariant inductive under adversarial flood")

    refill = Solver()
    refill.add(memory_inv(pending, tokens, processed, log_lines, seats, spectators, c))
    refill.add(
        tokens2
        == If(tokens + 1 > c["rateBucketCapacity"], c["rateBucketCapacity"], tokens + 1)
    )
    refill.add(pending2 == pending, processed2 == processed, log2 == log_lines)
    refill.add(seats2 == seats, spectators2 == spectators)
    refill.add(Not(memory_inv(pending2, tokens2, processed2, log2, seats2, spectators2, c)))
    prove_unsat(refill, "token refill preserves memory invariant")

    join = Solver()
    join.add(memory_inv(pending, tokens, processed, log_lines, seats, spectators, c))
    join.add(spectators < c["maxSpectators"])
    join.add(spectators2 == spectators + 1)
    join.add(pending2 == pending, tokens2 == tokens, processed2 == processed, log2 == log_lines)
    join.add(seats2 == seats)
    join.add(Not(memory_inv(pending2, tokens2, processed2, log2, seats2, spectators2, c)))
    prove_unsat(join, "spectator cap preserves memory invariant")


def prove_unbounded_without_limit(c: dict) -> None:
    pending = Int("pending")
    flood = Int("flood")
    solver = Solver()
    solver.add(pending == 0)
    solver.add(flood == c["maxPendingTasks"] + 1)
    solver.add(pending + flood > c["maxPendingTasks"])
    if solver.check().r != 1:
        raise AssertionError("expected unbounded queue counterexample")
    print("SAT    unlimited ingress exceeds MAX_PENDING_TASKS")


def sliding_window_bound(c: dict) -> None:
    window = Int("window_accepts")
    solver = Solver()
    solver.add(window >= 0, window <= c["rateBucketCapacity"])
    solver.add(window > c["maxPendingClientTasks"])
    prove_unsat(solver, "sliding-window accepts stay within client queue cap")


def main() -> None:
    constants = load_constants()
    prove_inductive(constants)
    prove_unbounded_without_limit(constants)
    sliding_window_bound(constants)
    print(
        "BoundedCommandQueue: pending<=%s processed<=%s log<=%s seats<=%s spectators<=%s"
        % (
            constants["maxPendingTasks"],
            constants["maxProcessedCommands"],
            constants["maxLogLines"],
            constants["maxSeats"],
            constants["maxSpectators"],
        )
    )


if __name__ == "__main__":
    main()
