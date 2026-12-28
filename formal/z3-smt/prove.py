"""Inductive proofs and k-step bounded model checking for Coup invariants."""

from __future__ import annotations

import os
import time
from typing import Any, Iterable

from z3 import And, If, IntVal, Not, Or, Solver, Sum, sat, unsat, unknown

from coup_model import (
    ACT_ASSASSINATE,
    ACT_COUP,
    ACT_FOREIGN_AID,
    ACT_STEAL,
    ASSASSINATE_COST,
    CARD_COUNT,
    CMD_ASSASSINATE,
    CMD_BLOCK,
    CMD_CHALLENGE,
    CMD_COUP,
    CMD_COUNT,
    CMD_EXCHANGE,
    CMD_FOREIGN_AID,
    CMD_INCOME,
    CMD_PASS,
    CMD_STEAL,
    CMD_TAX,
    CMD_NAMES,
    COUP_COST,
    DEFAULT_GUARDS,
    Guards,
    MAX_PLAYERS,
    MIN_PLAYERS,
    MUST_COUP_COINS,
    PH_ACTION,
    PH_ACTION_CHALLENGE,
    PH_BLOCK,
    PH_BLOCK_CHALLENGE,
    PH_OVER,
    PH_PROVE,
    STEAL_AMOUNT,
    SymCmd,
    SymState,
    dump_cmd,
    dump_state,
    fresh_cmd,
    fresh_state,
    initial_constraints,
    invariant,
    legal,
    living_count,
    safety_nonnegative_and_cards,
    select,
    total_cards,
    transition_constraints,
    zmin,
)

def _env_int(name: str, default: int) -> int:
    raw = os.environ.get(name)
    return int(raw) if raw else default


SOLVER_TIMEOUT_MS = 300_000
BMC_K = _env_int("COUP_Z3_BMC_K", 12)
BMC_PLAYER_COUNTS = tuple(
    int(part) for part in os.environ.get("COUP_Z3_BMC_PLAYERS", "2,3").split(",") if part
)
BMC_K_BY_PLAYERS = {
    2: _env_int("COUP_Z3_BMC_N2", BMC_K),
    3: _env_int("COUP_Z3_BMC_N3", 8 if BMC_K >= 8 else BMC_K),
}


class ProofFailure(RuntimeError):
    pass


def _solver() -> Solver:
    solver = Solver()
    solver.set("timeout", SOLVER_TIMEOUT_MS)
    return solver


def _check_unsat(solver: Solver, name: str) -> dict[str, Any]:
    started = time.perf_counter()
    result = solver.check()
    elapsed_ms = int((time.perf_counter() - started) * 1000)
    if result == unknown:
        raise ProofFailure(f"{name}: Z3 returned unknown ({solver.reason_unknown()})")
    if result != unsat:
        model = solver.model() if result == sat else None
        raise ProofFailure(f"{name}: expected unsat, got {result}; model={model}")
    return {"name": name, "result": "unsat", "elapsed_ms": elapsed_ms}


def _check_sat(solver: Solver, name: str) -> tuple[dict[str, Any], Any]:
    started = time.perf_counter()
    result = solver.check()
    elapsed_ms = int((time.perf_counter() - started) * 1000)
    if result == unknown:
        raise ProofFailure(f"{name}: Z3 returned unknown ({solver.reason_unknown()})")
    if result != sat:
        raise ProofFailure(f"{name}: expected sat, got {result}")
    return {"name": name, "result": "sat", "elapsed_ms": elapsed_ms}, solver.model()


def prove_base_case(n: int) -> dict[str, Any]:
    s = fresh_state(n, f"base{n}")
    solver = _solver()
    solver.add(initial_constraints(s, start=0))
    solver.add(Not(invariant(s)))
    return _check_unsat(solver, f"base_case_n{n}")


def prove_inductive_step(n: int, guards: Guards = DEFAULT_GUARDS) -> dict[str, Any]:
    """Inductive step, discharged per command kind so 5- and 6-player queries finish."""
    started = time.perf_counter()
    parts: list[dict[str, Any]] = []
    for kind in range(CMD_COUNT):
        s = fresh_state(n, f"ind{n}k{kind}")
        t = fresh_state(n, f"ind{n}k{kind}n")
        c = fresh_cmd(f"ind{n}k{kind}c")
        solver = _solver()
        solver.add(invariant(s))
        solver.add(c.kind == kind)
        solver.add(legal(s, c, guards))
        solver.add(transition_constraints(s, t, c, guards))
        solver.add(Not(invariant(t)))
        parts.append(_check_unsat(solver, f"inductive_step_n{n}_{CMD_NAMES[kind]}"))
    elapsed_ms = int((time.perf_counter() - started) * 1000)
    return {
        "name": f"inductive_step_n{n}",
        "result": "unsat",
        "elapsed_ms": elapsed_ms,
        "parts": parts,
    }


def prove_safety_from_invariant(n: int) -> dict[str, Any]:
    s = fresh_state(n, f"safe{n}")
    solver = _solver()
    solver.add(invariant(s))
    solver.add(Not(safety_nonnegative_and_cards(s)))
    return _check_unsat(solver, f"safety_coins_cards_n{n}")


def prove_dead_cannot_act(n: int) -> dict[str, Any]:
    s = fresh_state(n, f"dead{n}")
    c = fresh_cmd(f"dead{n}c")
    solver = _solver()
    solver.add(invariant(s))
    solver.add(s.phase != PH_OVER)
    solver.add(select(s.live, c.player) == 0)
    solver.add(legal(s, c))
    return _check_unsat(solver, f"dead_cannot_act_n{n}")


def prove_no_self_target(n: int) -> dict[str, Any]:
    s = fresh_state(n, f"selft{n}")
    c = fresh_cmd(f"selft{n}c")
    solver = _solver()
    solver.add(invariant(s))
    solver.add(s.phase == PH_ACTION)
    solver.add(Or(c.kind == CMD_COUP, c.kind == CMD_ASSASSINATE, c.kind == CMD_STEAL))
    solver.add(c.target == c.player)
    solver.add(legal(s, c))
    return _check_unsat(solver, f"no_self_target_n{n}")


def prove_no_self_challenge_or_block(n: int) -> dict[str, Any]:
    s = fresh_state(n, f"selfc{n}")
    c = fresh_cmd(f"selfc{n}c")
    solver = _solver()
    solver.add(invariant(s))
    solver.add(
        Or(
            And(s.phase == PH_ACTION_CHALLENGE, c.kind == CMD_CHALLENGE, c.player == s.actor),
            And(s.phase == PH_ACTION_CHALLENGE, c.kind == CMD_PASS, c.player == s.actor),
            And(s.phase == PH_BLOCK_CHALLENGE, c.kind == CMD_CHALLENGE, c.player == s.blocker),
            And(s.phase == PH_BLOCK_CHALLENGE, c.kind == CMD_PASS, c.player == s.blocker),
            And(s.phase == PH_BLOCK, c.kind == CMD_BLOCK, s.action != ACT_FOREIGN_AID, c.player == s.actor),
            And(s.phase == PH_BLOCK, c.kind == CMD_BLOCK, s.action == ACT_FOREIGN_AID, c.player == s.actor),
        )
    )
    solver.add(legal(s, c))
    return _check_unsat(solver, f"no_self_challenge_block_n{n}")


def prove_must_coup(n: int) -> dict[str, Any]:
    s = fresh_state(n, f"must{n}")
    c = fresh_cmd(f"must{n}c")
    solver = _solver()
    solver.add(invariant(s))
    solver.add(s.phase == PH_ACTION)
    solver.add(select(s.coins, s.actor) >= MUST_COUP_COINS)
    solver.add(c.player == s.actor)
    solver.add(
        Or(
            c.kind == CMD_INCOME,
            c.kind == CMD_FOREIGN_AID,
            c.kind == CMD_TAX,
            c.kind == CMD_ASSASSINATE,
            c.kind == CMD_STEAL,
            c.kind == CMD_EXCHANGE,
        )
    )
    solver.add(legal(s, c))
    return _check_unsat(solver, f"must_coup_n{n}")


def prove_must_coup_allows_coup(n: int) -> dict[str, Any]:
    """A living actor with >=10 coins and a living opponent can Coup."""
    s = fresh_state(n, f"mustok{n}")
    c = fresh_cmd(f"mustok{n}c")
    solver = _solver()
    solver.add(invariant(s))
    solver.add(s.phase == PH_ACTION)
    solver.add(select(s.coins, s.actor) >= MUST_COUP_COINS)
    solver.add(c.player == s.actor)
    solver.add(c.kind == CMD_COUP)
    solver.add(c.target != s.actor)
    solver.add(c.target >= 0)
    solver.add(c.target < n)
    solver.add(select(s.live, c.target) > 0)
    solver.add(legal(s, c))
    rec, _model = _check_sat(solver, f"must_coup_coup_available_n{n}")
    return rec


def prove_coin_deltas(n: int) -> list[dict[str, Any]]:
    results: list[dict[str, Any]] = []

    # Coup declaration pays exactly 7.
    s = fresh_state(n, f"dcoup{n}")
    t = fresh_state(n, f"dcoup{n}n")
    c = fresh_cmd(f"dcoup{n}c")
    solver = _solver()
    solver.add(invariant(s))
    solver.add(legal(s, c))
    solver.add(transition_constraints(s, t, c))
    solver.add(s.phase == PH_ACTION)
    solver.add(c.kind == CMD_COUP)
    actor_before = select(s.coins, s.actor)
    actor_after = select(t.coins, s.actor)
    target_live = select(s.live, c.target)
    target_coins = select(s.coins, c.target)
    eliminated = target_live == 1
    expected_treasury = s.treasury + COUP_COST + If(eliminated, target_coins, 0)
    solver.add(
        Or(
            actor_after != actor_before - COUP_COST,
            t.treasury != expected_treasury,
            If(Not(eliminated), select(t.coins, c.target) != target_coins, select(t.coins, c.target) != 0),
        )
    )
    results.append(_check_unsat(solver, f"coup_delta_n{n}"))

    # Assassinate declaration pays exactly 3.
    s = fresh_state(n, f"dass{n}")
    t = fresh_state(n, f"dass{n}n")
    c = fresh_cmd(f"dass{n}c")
    solver = _solver()
    solver.add(invariant(s))
    solver.add(legal(s, c))
    solver.add(transition_constraints(s, t, c))
    solver.add(s.phase == PH_ACTION)
    solver.add(c.kind == CMD_ASSASSINATE)
    actor_before = select(s.coins, s.actor)
    actor_after = select(t.coins, s.actor)
    solver.add(
        Or(
            actor_after != actor_before - ASSASSINATE_COST,
            t.treasury != s.treasury + ASSASSINATE_COST,
            select(t.coins, c.target) != select(s.coins, c.target),
        )
    )
    results.append(_check_unsat(solver, f"assassinate_declare_delta_n{n}"))

    # Steal resolution transfers min(2, target coins). We detect resolution by
    # starting from awaitBlock of Steal with a single pending passer, or from
    # a 2-player... easier: start from awaitAction? Steal does not resolve on
    # declare. Prove the resolve delta from a block-pass that empties pending.
    s = fresh_state(n, f"dsteal{n}")
    t = fresh_state(n, f"dsteal{n}n")
    c = fresh_cmd(f"dsteal{n}c")
    solver = _solver()
    solver.add(invariant(s))
    solver.add(legal(s, c))
    solver.add(transition_constraints(s, t, c))
    solver.add(s.phase == PH_BLOCK)
    solver.add(s.action == ACT_STEAL)
    solver.add(c.kind == CMD_PASS)
    # Force this pass to be the last pending responder.
    pending_others = []
    for i in range(n):
        pending_others.append(If(And(s.pending[i] == 1, c.player != i), 1, 0))
    solver.add(Sum(pending_others) == 0)
    solver.add(select(s.pending, c.player) == 1)
    amount = zmin(select(s.coins, s.target), STEAL_AMOUNT)
    thief_before = select(s.coins, s.actor)
    target_before = select(s.coins, s.target)
    thief_after = select(t.coins, s.actor)
    target_after = select(t.coins, s.target)
    solver.add(
        Or(
            thief_after != thief_before + amount,
            target_after != target_before - amount,
            t.treasury != s.treasury,
        )
    )
    results.append(_check_unsat(solver, f"steal_resolve_delta_n{n}"))

    # Failed Assassinate claim refunds exactly 3.
    s = fresh_state(n, f"dref{n}")
    t = fresh_state(n, f"dref{n}n")
    c = fresh_cmd(f"dref{n}c")
    solver = _solver()
    solver.add(invariant(s))
    solver.add(legal(s, c))
    solver.add(transition_constraints(s, t, c))
    solver.add(s.phase == PH_PROVE)
    solver.add(s.source == 0)
    solver.add(s.action == ACT_ASSASSINATE)
    solver.add(s.assassinate_paid == 1)
    solver.add(c.kind == 11)  # concede
    solver.add(c.player == s.claimant)
    # Claimant may lose their last influence and dump remaining coins; the
    # actor's fee still returns first, so actor coins rise by 3 unless the
    # actor is the claimant who is eliminated by the concede.
    actor_is_claimant = s.actor == s.claimant
    claimant_dies = select(s.live, s.claimant) == 1
    expected_actor = If(
        And(actor_is_claimant, claimant_dies),
        0,
        select(s.coins, s.actor) + ASSASSINATE_COST,
    )
    solver.add(select(t.coins, s.actor) != expected_actor)
    results.append(_check_unsat(solver, f"assassinate_refund_delta_n{n}"))
    return results


def prove_bmc(n: int, k: int = BMC_K) -> list[dict[str, Any]]:
    results: list[dict[str, Any]] = []
    states = [fresh_state(n, f"bmc{n}_{i}") for i in range(k + 1)]
    cmds = [fresh_cmd(f"bmc{n}c_{i}") for i in range(k)]
    solver = _solver()
    solver.add(initial_constraints(states[0], start=0))
    solver.add(invariant(states[0]))
    for step in range(k):
        s = states[step]
        t = states[step + 1]
        c = cmds[step]
        # At game over the only "step" is stutter; otherwise a legal command.
        solver.add(
            Or(
                And(s.phase == PH_OVER, transition_constraints(s, t, c)),
                And(s.phase != PH_OVER, legal(s, c), transition_constraints(s, t, c)),
            )
        )
        # Check safety at this horizon, incrementally.
        solver.push()
        solver.add(
            Or(
                Not(safety_nonnegative_and_cards(t)),
                t.treasury < 0,
                total_cards(t) > CARD_COUNT,
                Not(invariant(t)),
            )
        )
        rec = _check_unsat(solver, f"bmc_n{n}_k{step + 1}")
        print(f"  {rec['name']}: {rec['result']} ({rec['elapsed_ms']} ms)", flush=True)
        results.append(rec)
        solver.pop()
        solver.add(invariant(t))
    return results


def prove_win_condition(n: int) -> dict[str, Any]:
    s = fresh_state(n, f"win{n}")
    t = fresh_state(n, f"win{n}n")
    c = fresh_cmd(f"win{n}c")
    solver = _solver()
    solver.add(invariant(s))
    solver.add(legal(s, c))
    solver.add(transition_constraints(s, t, c))
    solver.add(living_count(t) == 1)
    solver.add(t.phase != PH_OVER)
    return _check_unsat(solver, f"win_when_one_living_n{n}")


def run_all_proofs(player_counts: Iterable[int] | None = None) -> dict[str, Any]:
    counts = list(player_counts) if player_counts is not None else list(range(MIN_PLAYERS, MAX_PLAYERS + 1))
    records: list[dict[str, Any]] = []
    for n in counts:
        records.append(prove_base_case(n))
        records.append(prove_safety_from_invariant(n))
        records.append(prove_inductive_step(n))
        records.append(prove_dead_cannot_act(n))
        records.append(prove_no_self_target(n))
        records.append(prove_no_self_challenge_or_block(n))
        records.append(prove_must_coup(n))
        records.append(prove_must_coup_allows_coup(n))
        records.extend(prove_coin_deltas(n))
        records.append(prove_win_condition(n))
        if n in BMC_PLAYER_COUNTS:
            horizon = BMC_K_BY_PLAYERS.get(n, BMC_K)
            print(f"BMC n={n} k=1..{horizon}", flush=True)
            records.extend(prove_bmc(n, horizon))
    return {
        "ok": True,
        "player_counts": counts,
        "bmc_k": BMC_K,
        "proofs": records,
        "unsat": sum(1 for r in records if r["result"] == "unsat"),
        "sat": sum(1 for r in records if r["result"] == "sat"),
    }
