"""Mutation proofs: removing a guard yields a sat counterexample."""

from __future__ import annotations

from dataclasses import replace
from typing import Any

from z3 import And, Not, Or, Solver, sat

from coup_model import (
    CMD_BLOCK,
    CMD_CHALLENGE,
    CMD_COUP,
    CMD_INCOME,
    CMD_STEAL,
    DEFAULT_GUARDS,
    MUST_COUP_COINS,
    PH_ACTION,
    PH_ACTION_CHALLENGE,
    PH_BLOCK,
    STEAL_AMOUNT,
    dump_cmd,
    dump_state,
    fresh_cmd,
    fresh_state,
    invariant,
    legal,
    select,
    transition_constraints,
)
from prove import ProofFailure, _check_sat, _check_unsat, _solver, prove_inductive_step, prove_must_coup


def _sat_query(name: str, solver: Solver, s, c, t=None) -> dict[str, Any]:
    rec, model = _check_sat(solver, name)
    rec["counterexample"] = {
        "state": dump_state(model, s),
        "command": dump_cmd(model, c),
    }
    if t is not None:
        rec["counterexample"]["next"] = dump_state(model, t)
    return rec


def mutate_must_coup(n: int = 3) -> dict[str, Any]:
    guards = replace(DEFAULT_GUARDS, must_coup=False)
    s = fresh_state(n, "mut_mc")
    c = fresh_cmd("mut_mc_c")
    solver = _solver()
    solver.add(invariant(s))
    solver.add(s.phase == PH_ACTION)
    solver.add(select(s.coins, s.actor) >= MUST_COUP_COINS)
    solver.add(c.player == s.actor)
    solver.add(c.kind == CMD_INCOME)
    solver.add(legal(s, c, guards))
    rec = _sat_query("mutation_must_coup_removed_sat", solver, s, c)

    # Restored guard: same query is unsat.
    s2 = fresh_state(n, "mut_mc_ok")
    c2 = fresh_cmd("mut_mc_ok_c")
    clean = _solver()
    clean.add(invariant(s2))
    clean.add(s2.phase == PH_ACTION)
    clean.add(select(s2.coins, s2.actor) >= MUST_COUP_COINS)
    clean.add(c2.player == s2.actor)
    clean.add(c2.kind == CMD_INCOME)
    clean.add(legal(s2, c2, DEFAULT_GUARDS))
    rec["restored"] = _check_unsat(clean, "mutation_must_coup_restored_unsat")
    rec["restored_inductive"] = prove_must_coup(n)
    return rec


def mutate_self_target(n: int = 3) -> dict[str, Any]:
    guards = replace(DEFAULT_GUARDS, no_self_target=False)
    s = fresh_state(n, "mut_st")
    c = fresh_cmd("mut_st_c")
    solver = _solver()
    solver.add(invariant(s))
    solver.add(s.phase == PH_ACTION)
    solver.add(c.player == s.actor)
    solver.add(c.kind == CMD_COUP)
    solver.add(c.target == c.player)
    solver.add(select(s.coins, s.actor) >= 7)
    solver.add(select(s.coins, s.actor) < MUST_COUP_COINS)
    solver.add(legal(s, c, guards))
    rec = _sat_query("mutation_self_target_removed_sat", solver, s, c)

    s2 = fresh_state(n, "mut_st_ok")
    c2 = fresh_cmd("mut_st_ok_c")
    clean = _solver()
    clean.add(invariant(s2))
    clean.add(s2.phase == PH_ACTION)
    clean.add(c2.kind == CMD_COUP)
    clean.add(c2.target == c2.player)
    clean.add(legal(s2, c2, DEFAULT_GUARDS))
    rec["restored"] = _check_unsat(clean, "mutation_self_target_restored_unsat")
    return rec


def mutate_dead_actor(n: int = 3) -> dict[str, Any]:
    guards = replace(DEFAULT_GUARDS, living_only=False)
    s = fresh_state(n, "mut_dead")
    c = fresh_cmd("mut_dead_c")
    solver = _solver()
    # Full Inv already implies the actor and pending responders are living, so
    # the mutation query keeps only domain bounds and asks whether a dead seat
    # can issue a command once the living-only guard is removed.
    solver.add(s.bank == 50)
    solver.add(s.phase == PH_ACTION)
    solver.add(s.actor == 1)
    solver.add(c.player == 1)
    solver.add(c.kind == CMD_INCOME)
    solver.add(s.live[1] == 0)
    solver.add(s.revealed[1] == 2)
    solver.add(s.coins[1] == 0)
    solver.add(s.live[0] > 0)
    solver.add(s.live[2] > 0)
    solver.add(legal(s, c, guards))
    rec = _sat_query("mutation_dead_actor_removed_sat", solver, s, c)

    s2 = fresh_state(n, "mut_dead_ok")
    c2 = fresh_cmd("mut_dead_ok_c")
    clean = _solver()
    clean.add(invariant(s2))
    clean.add(select(s2.live, c2.player) == 0)
    clean.add(legal(s2, c2, DEFAULT_GUARDS))
    rec["restored"] = _check_unsat(clean, "mutation_dead_actor_restored_unsat")
    return rec


def mutate_self_challenge(n: int = 3) -> dict[str, Any]:
    guards = replace(DEFAULT_GUARDS, no_self_challenge=False, require_pending=False)
    s = fresh_state(n, "mut_sc")
    c = fresh_cmd("mut_sc_c")
    solver = _solver()
    solver.add(invariant(s))
    solver.add(s.phase == PH_ACTION_CHALLENGE)
    solver.add(c.player == s.actor)
    solver.add(c.kind == CMD_CHALLENGE)
    solver.add(legal(s, c, guards))
    rec = _sat_query("mutation_self_challenge_removed_sat", solver, s, c)

    s2 = fresh_state(n, "mut_sc_ok")
    c2 = fresh_cmd("mut_sc_ok_c")
    clean = _solver()
    clean.add(invariant(s2))
    clean.add(s2.phase == PH_ACTION_CHALLENGE)
    clean.add(c2.player == s2.actor)
    clean.add(c2.kind == CMD_CHALLENGE)
    clean.add(legal(s2, c2, DEFAULT_GUARDS))
    rec["restored"] = _check_unsat(clean, "mutation_self_challenge_restored_unsat")
    return rec


def mutate_steal_exact(n: int = 3) -> dict[str, Any]:
    """If Steal always takes 2, a 1-coin target can go negative."""
    guards = replace(DEFAULT_GUARDS, steal_exact=False)
    s = fresh_state(n, "mut_steal")
    t = fresh_state(n, "mut_steal_n")
    c = fresh_cmd("mut_steal_c")
    solver = _solver()
    solver.add(invariant(s))
    solver.add(s.phase == PH_BLOCK)
    solver.add(s.action == 5)  # steal
    solver.add(c.kind == 8)  # pass
    solver.add(select(s.pending, c.player) == 1)
    solver.add(select(s.coins, s.target) == 1)
    solver.add(legal(s, c, guards))
    solver.add(transition_constraints(s, t, c, guards))
    # Force last pending passer so the steal resolves.
    from z3 import If, Sum

    others = [If(And(s.pending[i] == 1, c.player != i), 1, 0) for i in range(n)]
    solver.add(Sum(others) == 0)
    solver.add(select(t.coins, s.target) < 0)
    rec = _sat_query("mutation_steal_exact_removed_sat", solver, s, c, t)

    s2 = fresh_state(n, "mut_steal_ok")
    t2 = fresh_state(n, "mut_steal_ok_n")
    c2 = fresh_cmd("mut_steal_ok_c")
    clean = _solver()
    clean.add(invariant(s2))
    clean.add(legal(s2, c2, DEFAULT_GUARDS))
    clean.add(transition_constraints(s2, t2, c2, DEFAULT_GUARDS))
    clean.add(Or(*[t2.coins[i] < 0 for i in range(n)], t2.treasury < 0))
    rec["restored"] = _check_unsat(clean, "mutation_steal_exact_restored_unsat")
    rec["restored_inductive"] = prove_inductive_step(n)
    return rec


def mutate_block_own_action(n: int = 3) -> dict[str, Any]:
    guards = replace(DEFAULT_GUARDS, block_eligibility=False)
    s = fresh_state(n, "mut_bl")
    c = fresh_cmd("mut_bl_c")
    solver = _solver()
    solver.add(invariant(s))
    solver.add(s.phase == PH_BLOCK)
    solver.add(c.kind == CMD_BLOCK)
    solver.add(c.player == s.actor)
    solver.add(c.role == 0)  # duke
    solver.add(s.action == 1)  # foreign aid
    solver.add(legal(s, c, guards))
    rec = _sat_query("mutation_block_own_removed_sat", solver, s, c)

    s2 = fresh_state(n, "mut_bl_ok")
    c2 = fresh_cmd("mut_bl_ok_c")
    clean = _solver()
    clean.add(invariant(s2))
    clean.add(s2.phase == PH_BLOCK)
    clean.add(c2.kind == CMD_BLOCK)
    clean.add(c2.player == s2.actor)
    clean.add(legal(s2, c2, DEFAULT_GUARDS))
    rec["restored"] = _check_unsat(clean, "mutation_block_own_restored_unsat")
    return rec


def run_mutations() -> dict[str, Any]:
    records = [
        mutate_must_coup(),
        mutate_self_target(),
        mutate_dead_actor(),
        mutate_self_challenge(),
        mutate_steal_exact(),
        mutate_block_own_action(),
    ]
    for rec in records:
        if rec.get("result") != "sat":
            raise ProofFailure(f"{rec.get('name')} did not produce a sat counterexample")
        restored = rec.get("restored")
        if not isinstance(restored, dict) or restored.get("result") != "unsat":
            raise ProofFailure(f"{rec.get('name')} did not restore to unsat")
        if "counterexample" not in rec:
            raise ProofFailure(f"{rec.get('name')} missing counterexample model")
    return {"ok": True, "mutations": records}
