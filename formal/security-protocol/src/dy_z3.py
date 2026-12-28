#!/usr/bin/env python3
"""Bounded symbolic Dolev-Yao verifier for the Coup WebSocket auth protocol.

Used as an independent check and as the fallback prover when ProVerif is
unavailable. Z3 searches for an attack trace against the same five properties
modeled in models/coup_auth.pv.
"""

from __future__ import annotations

import sys

from z3 import And, Bool, If, Int, Not, Or, Solver, sat, unsat

R1, R2 = 1, 2
P1, P2, S1, PR2, ATK1, ATK2, ATK_SPEC = 1, 2, 3, 4, 5, 6, 7
PLAYER, SPECTATOR = 1, 2

TP1, TP2, TS1, TR2, TATK1, TATK2, TATK_SPEC, FORGED = 11, 12, 13, 14, 15, 16, 17, 99

SESSIONS = {
    TP1: (R1, P1, PLAYER),
    TP2: (R1, P2, PLAYER),
    TS1: (R1, S1, SPECTATOR),
    TR2: (R2, PR2, PLAYER),
    TATK1: (R1, ATK1, PLAYER),
    TATK2: (R2, ATK2, PLAYER),
    TATK_SPEC: (R1, ATK_SPEC, SPECTATOR),
}

HONEST_TOKENS = (TP1, TP2, TS1, TR2)
HONEST_PLAYERS = ((R1, P1), (R1, P2), (R2, PR2))
TOKENS = tuple(list(SESSIONS) + [FORGED])
ROOMS = (R1, R2)
OCCS = (P1, P2, S1, PR2, ATK1, ATK2, ATK_SPEC)
BOUND = 8


def lookup_room(token_var):
    expr = 0
    for tok, (room, _occ, _role) in SESSIONS.items():
        expr = If(token_var == tok, room, expr)
    return expr


def lookup_occ(token_var):
    expr = 0
    for tok, (_room, occ, _role) in SESSIONS.items():
        expr = If(token_var == tok, occ, expr)
    return expr


def lookup_role(token_var):
    expr = 0
    for tok, (_room, _occ, role) in SESSIONS.items():
        expr = If(token_var == tok, role, expr)
    return expr


def search_attack(
    *,
    trust_claimed_id: bool = False,
    skip_token_lookup: bool = False,
    allow_spectator_act: bool = False,
    leak_broadcast_tokens: bool = False,
    client_chooses_room: bool = False,
) -> tuple[bool, str]:
    """Return (attack_found, detail)."""
    solver = Solver()
    solver.set("timeout", 20000)

    knows = [{tok: Bool(f"knows_{step}_{tok}") for tok in TOKENS} for step in range(BOUND + 1)]
    solver.add(knows[0][TATK1] == True)
    solver.add(knows[0][TATK2] == True)
    solver.add(knows[0][TATK_SPEC] == True)
    solver.add(knows[0][FORGED] == True)
    for tok in HONEST_TOKENS:
        solver.add(knows[0][tok] == False)

    attack_flags = []

    for i in range(BOUND):
        hello_tok = Int(f"hello_tok_{i}")
        claimed = Int(f"claimed_{i}")
        client_room = Int(f"client_room_{i}")
        hello_ok = Bool(f"hello_ok_{i}")
        bound_room = Int(f"bound_room_{i}")
        bound_occ = Int(f"bound_occ_{i}")
        bound_role = Int(f"bound_role_{i}")
        acted = Bool(f"acted_{i}")
        acted_room = Int(f"acted_room_{i}")
        acted_occ = Int(f"acted_occ_{i}")
        spec_acted = Bool(f"spec_acted_{i}")

        solver.add(Or([hello_tok == tok for tok in TOKENS]))
        solver.add(Or([claimed == occ for occ in OCCS]))
        solver.add(Or([client_room == room for room in ROOMS]))

        knows_presented = Or([And(hello_tok == tok, knows[i][tok]) for tok in TOKENS])
        issued = Or([hello_tok == tok for tok in SESSIONS])
        if skip_token_lookup:
            solver.add(hello_ok == knows_presented)
            solver.add(bound_occ == claimed)
            solver.add(bound_role == PLAYER)
            solver.add(bound_room == client_room)
        else:
            solver.add(hello_ok == And(issued, knows_presented))
            solver.add(bound_occ == If(hello_ok, lookup_occ(hello_tok), 0))
            solver.add(bound_role == If(hello_ok, lookup_role(hello_tok), 0))
            if client_chooses_room:
                solver.add(bound_room == If(hello_ok, client_room, 0))
            else:
                solver.add(bound_room == If(hello_ok, lookup_room(hello_tok), 0))

        if trust_claimed_id:
            apply_occ = claimed
        else:
            apply_occ = bound_occ

        if allow_spectator_act:
            player_gate = Or(bound_role == PLAYER, bound_role == SPECTATOR)
        else:
            player_gate = bound_role == PLAYER
        id_gate = True if trust_claimed_id else claimed == bound_occ
        solver.add(acted == And(hello_ok, player_gate, id_gate))
        solver.add(acted_room == If(acted, bound_room, 0))
        solver.add(acted_occ == If(acted, apply_occ, 0))
        solver.add(
            spec_acted
            == And(hello_ok, bound_role == SPECTATOR, acted)
        )

        for tok in TOKENS:
            leaked = leak_broadcast_tokens and tok in HONEST_TOKENS
            solver.add(knows[i + 1][tok] == Or(knows[i][tok], leaked))

        hijack = And(
            acted,
            Or([And(acted_room == room, acted_occ == occ) for room, occ in HONEST_PLAYERS]),
        )
        cross = And(
            acted,
            Or(
                And(acted_occ == PR2, acted_room == R1),
                And(acted_occ == P1, acted_room == R2),
                And(acted_occ == P2, acted_room == R2),
            ),
        )
        forged = And(hello_ok, hello_tok == FORGED)
        leaked_honest = Or([knows[i + 1][tok] for tok in HONEST_TOKENS])
        wrong_room = Or(
            And(hello_ok, hello_tok == TR2, bound_room != R2),
            And(hello_ok, hello_tok == TATK2, bound_room != R2),
            And(hello_ok, hello_tok == TATK1, bound_room != R1),
        )
        attack_flags.extend([hijack, cross, spec_acted, forged, leaked_honest, wrong_room])

    solver.add(Or(attack_flags))
    result = solver.check()
    if result == sat:
        return True, "attack trace exists"
    if result == unsat:
        return False, "no attack trace"
    return True, f"solver returned {result}"


def main() -> int:
    print("Z3 Dolev-Yao bounded verifier")

    honest_attack, honest_detail = search_attack()
    if honest_attack:
        print(f"FAIL  honest protocol: {honest_detail}")
        return 1
    print(f"PASS  honest protocol: {honest_detail} for all five properties")

    mutants = [
        ("trust claimed playerId", {"trust_claimed_id": True}),
        ("skip token lookup", {"skip_token_lookup": True}),
        ("allow spectator commands", {"allow_spectator_act": True}),
        ("broadcast leaks tokens", {"leak_broadcast_tokens": True}),
        ("client chooses room", {"client_chooses_room": True}),
    ]
    for name, flags in mutants:
        found, detail = search_attack(**flags)
        if not found:
            print(f"FAIL  mutant {name}: verifier missed the broken auth check ({detail})")
            return 1
        print(f"PASS  mutant {name}: {detail}")

    print("Z3 PASS")
    return 0


if __name__ == "__main__":
    sys.exit(main())
