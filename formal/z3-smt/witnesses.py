"""Synthesize concrete edge-case states with Z3 sat witnesses."""

from __future__ import annotations

import json
from pathlib import Path
from typing import Any

from z3 import And, Not, Or, sat

from cards import partition_for_counts
from coup_model import (
    ACT_ASSASSINATE,
    ACT_FOREIGN_AID,
    ACT_STEAL,
    CMD_ASSASSINATE,
    CMD_COUP,
    CMD_INCOME,
    CMD_STEAL,
    DEFAULT_BANK,
    MUST_COUP_COINS,
    PH_ACTION,
    PH_ACTION_CHALLENGE,
    PH_BLOCK,
    dump_state,
    fresh_cmd,
    fresh_state,
    initial_constraints,
    invariant,
    legal,
    select,
)
from prove import _solver


ROLE_NAMES = ["duke", "assassin", "captain", "ambassador", "contessa"]
ACTION_KIND = {
    0: "income",
    1: "foreignAid",
    2: "coup",
    3: "tax",
    4: "assassinate",
    5: "steal",
    6: "exchange",
}


def _pid(i: int) -> str:
    return f"P{i}"


def _engine_state(model_state: dict[str, Any], phase: dict[str, Any] | None = None) -> dict[str, Any]:
    n = int(model_state["n"])
    players_meta = model_state["players"]
    live = [int(p["live"]) for p in players_meta]
    revealed = [int(p["revealed"]) for p in players_meta]
    drawn = int(model_state["drawn"])
    parts = partition_for_counts(live, revealed, drawn)
    players = []
    for i, meta in enumerate(players_meta):
        players.append(
            {
                "id": _pid(i),
                "coins": int(meta["coins"]),
                "influences": parts["players"][i]["influences"],
                "revealed": parts["players"][i]["revealed"],
            }
        )
    actor = _pid(int(model_state["actor"]))
    if phase is None:
        phase_name = model_state["phaseName"]
        if phase_name == "awaitAction":
            phase = {"kind": "awaitAction", "actor": actor}
        elif phase_name == "gameOver":
            phase = {"kind": "gameOver", "winner": _pid(int(model_state["winner"]))}
        else:
            raise RuntimeError(f"phase payload required for {phase_name}")
    return {
        "players": players,
        "deck": parts["deck"],
        "drawn": parts["drawn"],
        "treasury": int(model_state["treasury"]),
        "bank": int(model_state["bank"]),
        "phase": phase,
        "actor": actor,
        "turn": int(model_state["turn"]),
    }


def _solve_state(name: str, n: int, extra) -> dict[str, Any]:
    s = fresh_state(n, name)
    solver = _solver()
    solver.add(invariant(s))
    extra(s, solver)
    result = solver.check()
    if result != sat:
        raise RuntimeError(f"{name}: expected sat witness, got {result}")
    return dump_state(solver.model(), s)


def synthesize_witnesses() -> dict[str, Any]:
    cases: list[dict[str, Any]] = []

    # Official 2-player and 3-player openings.
    for n, start_coins in ((2, [1, 2]), (3, [2, 2, 2])):
        s = fresh_state(n, f"init{n}")
        solver = _solver()
        solver.add(initial_constraints(s, 0))
        if solver.check() != sat:
            raise RuntimeError("initial state unsat")
        dumped = dump_state(solver.model(), s)
        cases.append(
            {
                "id": f"initial-{n}p",
                "kind": "setupCoins",
                "state": _engine_state(dumped),
                "expectCoins": start_coins,
                "expectTreasury": DEFAULT_BANK - sum(start_coins),
            }
        )

    # Mandatory Coup at 10 coins: Income is illegal, Coup is legal.
    dumped = _solve_state(
        "must10",
        3,
        lambda s, sol: sol.add(
            s.phase == PH_ACTION,
            s.actor == 0,
            s.coins[0] == 10,
            s.live[0] == 2,
            s.live[1] > 0,
        ),
    )
    st = _engine_state(dumped)
    cases.append(
        {
            "id": "must-coup-income-rejected",
            "kind": "apply",
            "state": st,
            "playerId": "P0",
            "command": {"kind": "income"},
            "expect": {"ok": False, "code": "mustCoup"},
        }
    )
    cases.append(
        {
            "id": "must-coup-allowed",
            "kind": "apply",
            "state": st,
            "playerId": "P0",
            "command": {"kind": "coup", "target": "P1"},
            "expect": {"ok": True, "actorCoinsDelta": -7},
        }
    )
    cases.append(
        {
            "id": "must-coup-legal-moves",
            "kind": "legalKinds",
            "state": st,
            "playerId": "P0",
            "expectKinds": ["coup"],
        }
    )

    dumped9 = _solve_state(
        "coins9",
        3,
        lambda s, sol: sol.add(s.phase == PH_ACTION, s.actor == 0, s.coins[0] == 9, s.live[0] > 0),
    )
    cases.append(
        {
            "id": "nine-coins-income-legal",
            "kind": "apply",
            "state": _engine_state(dumped9),
            "playerId": "P0",
            "command": {"kind": "income"},
            "expect": {"ok": True},
        }
    )

    # Self-target and dead target.
    dumped = _solve_state(
        "selft",
        3,
        lambda s, sol: sol.add(
            s.phase == PH_ACTION,
            s.actor == 0,
            s.coins[0] >= 7,
            s.coins[0] < 10,
            s.live[1] > 0,
        ),
    )
    st = _engine_state(dumped)
    for action in ("coup", "assassinate", "steal"):
        cases.append(
            {
                "id": f"self-target-{action}",
                "kind": "apply",
                "state": st,
                "playerId": "P0",
                "command": {"kind": action, "target": "P0"},
                "expect": {"ok": False, "code": "cannotTargetSelf"},
            }
        )

    dumped_dead = _solve_state(
        "dead",
        3,
        lambda s, sol: sol.add(
            s.phase == PH_ACTION,
            s.actor == 0,
            s.coins[0] < MUST_COUP_COINS,
            s.live[1] == 0,
            s.coins[1] == 0,
            s.revealed[1] == 2,
            s.live[2] > 0,
        ),
    )
    st_dead = _engine_state(dumped_dead)
    cases.append(
        {
            "id": "dead-cannot-act",
            "kind": "apply",
            "state": st_dead,
            "playerId": "P1",
            "command": {"kind": "income"},
            "expect": {"ok": False, "code": "eliminated"},
        }
    )
    cases.append(
        {
            "id": "dead-cannot-be-targeted",
            "kind": "apply",
            "state": st_dead,
            "playerId": "P0",
            "command": {"kind": "steal", "target": "P1"},
            "expect": {"ok": False, "code": "invalidTarget"},
        }
    )

    # Steal amounts 0, 1, 2.
    for amount, target_coins in ((0, 0), (1, 1), (2, 4)):
        dumped = _solve_state(
            f"steal{target_coins}",
            3,
            lambda s, sol, tc=target_coins: sol.add(
                s.phase == PH_ACTION,
                s.actor == 0,
                s.coins[0] == 2,
                s.coins[1] == tc,
                s.live[0] == 2,
                s.live[1] == 2,
                s.live[2] == 2,
            ),
        )
        cases.append(
            {
                "id": f"steal-from-{target_coins}",
                "kind": "script",
                "state": _engine_state(dumped),
                "steps": [
                    {"playerId": "P0", "command": {"kind": "steal", "target": "P1"}, "expect": {"ok": True}},
                    {"playerId": "P1", "command": {"kind": "pass"}, "expect": {"ok": True}},
                    {"playerId": "P2", "command": {"kind": "pass"}, "expect": {"ok": True}},
                    {"playerId": "P1", "command": {"kind": "pass"}, "expect": {"ok": True}},
                ],
                "expectCoins": {"P0": 2 + amount, "P1": target_coins - amount},
            }
        )

    # Assassinate pays 3 immediately.
    dumped = _solve_state(
        "asspay",
        3,
        lambda s, sol: sol.add(
            s.phase == PH_ACTION,
            s.actor == 0,
            s.coins[0] == 5,
            s.live[0] == 2,
            s.live[1] == 2,
        ),
    )
    cases.append(
        {
            "id": "assassinate-pays-3",
            "kind": "apply",
            "state": _engine_state(dumped),
            "playerId": "P0",
            "command": {"kind": "assassinate", "target": "P1"},
            "expect": {"ok": True, "actorCoinsDelta": -3, "treasuryDelta": 3},
        }
    )

    # Coup pays 7.
    dumped = _solve_state(
        "couppay",
        3,
        lambda s, sol: sol.add(
            s.phase == PH_ACTION,
            s.actor == 0,
            s.coins[0] == 7,
            s.live[1] == 2,
        ),
    )
    cases.append(
        {
            "id": "coup-pays-7",
            "kind": "apply",
            "state": _engine_state(dumped),
            "playerId": "P0",
            "command": {"kind": "coup", "target": "P1"},
            "expect": {"ok": True, "actorCoinsDelta": -7, "treasuryDelta": 7},
        }
    )

    # Empty treasury income takes 0.
    dumped = _solve_state(
        "emptybank",
        3,
        lambda s, sol: sol.add(
            s.phase == PH_ACTION,
            s.actor == 0,
            s.treasury == 0,
            s.coins[0] + s.coins[1] + s.coins[2] == DEFAULT_BANK,
            s.coins[0] < 10,
            s.live[0] > 0,
        ),
    )
    cases.append(
        {
            "id": "income-empty-treasury",
            "kind": "apply",
            "state": _engine_state(dumped),
            "playerId": "P0",
            "command": {"kind": "income"},
            "expect": {"ok": True, "actorCoinsDelta": 0, "treasuryDelta": 0},
        }
    )

    # Challenge window: actor cannot challenge self; living opponent can.
    dumped = _solve_state(
        "chal",
        3,
        lambda s, sol: sol.add(
            s.phase == PH_ACTION,
            s.actor == 0,
            s.coins[0] == 2,
            s.live[0] == 2,
            s.live[1] == 2,
            s.live[2] == 2,
        ),
    )
    cases.append(
        {
            "id": "tax-opens-challenge",
            "kind": "script",
            "state": _engine_state(dumped),
            "steps": [
                {"playerId": "P0", "command": {"kind": "tax"}, "expect": {"ok": True}},
                {
                    "playerId": "P0",
                    "command": {"kind": "challenge"},
                    "expect": {"ok": False, "code": "cannotChallengeSelf"},
                },
                {"playerId": "P1", "command": {"kind": "challenge"}, "expect": {"ok": True}},
            ],
        }
    )

    # Foreign aid: actor cannot block; opponent can.
    cases.append(
        {
            "id": "foreign-aid-block-eligibility",
            "kind": "script",
            "state": _engine_state(dumped),
            "steps": [
                {"playerId": "P0", "command": {"kind": "foreignAid"}, "expect": {"ok": True}},
                {
                    "playerId": "P0",
                    "command": {"kind": "block", "role": "duke"},
                    "expect": {"ok": False, "code": "notEligibleToBlock"},
                },
                {"playerId": "P1", "command": {"kind": "block", "role": "duke"}, "expect": {"ok": True}},
            ],
        }
    )

    # Dead player cannot challenge or block.
    cases.append(
        {
            "id": "dead-cannot-challenge",
            "kind": "script",
            "state": st_dead,
            "steps": [
                {"playerId": "P0", "command": {"kind": "tax"}, "expect": {"ok": True}},
                {
                    "playerId": "P1",
                    "command": {"kind": "challenge"},
                    "expect": {"ok": False, "code": "eliminated"},
                },
            ],
        }
    )
    cases.append(
        {
            "id": "dead-cannot-block",
            "kind": "script",
            "state": st_dead,
            "steps": [
                {"playerId": "P0", "command": {"kind": "foreignAid"}, "expect": {"ok": True}},
                {
                    "playerId": "P1",
                    "command": {"kind": "block", "role": "duke"},
                    "expect": {"ok": False, "code": "eliminated"},
                },
            ],
        }
    )

    # Assassinate with fewer than 3 coins.
    dumped = _solve_state(
        "poor",
        3,
        lambda s, sol: sol.add(s.phase == PH_ACTION, s.actor == 0, s.coins[0] == 2, s.live[1] > 0),
    )
    cases.append(
        {
            "id": "assassinate-needs-3",
            "kind": "apply",
            "state": _engine_state(dumped),
            "playerId": "P0",
            "command": {"kind": "assassinate", "target": "P1"},
            "expect": {"ok": False, "code": "insufficientCoins"},
        }
    )
    cases.append(
        {
            "id": "coup-needs-7",
            "kind": "apply",
            "state": _engine_state(dumped),
            "playerId": "P0",
            "command": {"kind": "coup", "target": "P1"},
            "expect": {"ok": False, "code": "insufficientCoins"},
        }
    )

    # SMT legal predicate agrees a 10-coin income is illegal.
    s = fresh_state(3, "smtlegal")
    c = fresh_cmd("smtlegalc")
    solver = _solver()
    solver.add(invariant(s), s.phase == PH_ACTION, s.actor == 0, s.coins[0] >= MUST_COUP_COINS)
    solver.add(c.player == 0, c.kind == CMD_INCOME, legal(s, c))
    if solver.check() == sat:
        raise RuntimeError("SMT legal allowed income at 10 coins")

    return {"ok": True, "cases": cases, "count": len(cases)}


def write_witnesses(path: Path) -> dict[str, Any]:
    payload = synthesize_witnesses()
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(payload, indent=2) + "\n", encoding="utf-8")
    return payload


if __name__ == "__main__":
    out = Path(__file__).resolve().parent / "out" / "witnesses.json"
    data = write_witnesses(out)
    print(f"wrote {data['count']} witnesses to {out}")
