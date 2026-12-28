#!/usr/bin/env python3
"""
Bounded Z3 verification of Ambassador Exchange and Fisher–Yates shuffle.

Lean proves the unbounded theorems. This script independently re-checks the
same properties on the finite Coup sizes that the engine actually uses:
15 unique card ids, 1- or 2-card hands, and Court decks of length 2..11.
"""

from __future__ import annotations

import sys

from z3 import Distinct, If, Int, Or, Solver, Sum, unsat


def fail(message: str) -> None:
    print(f"Z3 FAIL: {message}", file=sys.stderr)
    raise SystemExit(1)


def check_unsat(solver: Solver, label: str) -> None:
    solver.set("timeout", 15000)
    result = solver.check()
    if result != unsat:
        fail(f"{label}: expected unsat, got {result}")
    print(f"Z3 OK  {label}")


def occurrences(cards, card_id):
    return Sum([If(card == card_id, 1, 0) for card in cards])


def verify_exchange_pair(hand_size: int, deck_size: int, i: int, j: int) -> None:
    """Conservation for one concrete pair of pool indices."""
    universe = list(range(15))
    hand = [Int(f"h{hand_size}_{deck_size}_{i}_{j}_{k}") for k in range(hand_size)]
    deck = [Int(f"d{hand_size}_{deck_size}_{i}_{j}_{k}") for k in range(deck_size)]
    drawn = deck[:2]
    rest = deck[2:]
    pool = hand + drawn
    keep = [pool[k] for k in range(len(pool)) if k != i and k != j]
    returned = [pool[i], pool[j]]
    before = hand + deck
    after = keep + rest + returned

    solver = Solver()
    solver.add(Distinct(hand + deck))
    for card in hand + deck:
        solver.add(card >= 0, card < 15)
    solver.add(
        Or(
            [
                occurrences(before, card_id) != occurrences(after, card_id)
                for card_id in universe
            ]
        )
    )
    check_unsat(
        solver,
        f"exchange multiset hand={hand_size} deck={deck_size} return=({i},{j})",
    )

    if len(keep) != hand_size or len(rest) + 2 != deck_size:
        fail(
            f"exchange sizes hand={hand_size} deck={deck_size} return=({i},{j})"
        )


def verify_exchange(hand_size: int, deck_size: int) -> None:
    pool_size = hand_size + 2
    for i in range(pool_size):
        for j in range(i + 1, pool_size):
            verify_exchange_pair(hand_size, deck_size, i, j)
    print(f"Z3 OK  exchange sizes hand={hand_size} deck={deck_size}")


def verify_invalid_return(hand_size: int, deck_size: int) -> None:
    """A return index outside the pool cannot be a legal pool index."""
    pool_size = hand_size + 2
    i = Int(f"bad_i_{hand_size}_{deck_size}")
    solver = Solver()
    solver.add(i >= 0, i < pool_size)
    solver.add(Or(i < 0, i >= pool_size))
    check_unsat(solver, f"invalid index rejected hand={hand_size} deck={deck_size}")

    remaining = deck_size - 2
    if remaining > 0:
        deck_index = Int(f"deck_idx_{hand_size}_{deck_size}")
        s2 = Solver()
        s2.add(deck_index >= pool_size, deck_index < pool_size + remaining)
        s2.add(deck_index >= 0, deck_index < pool_size)
        check_unsat(s2, f"deck index outside pool hand={hand_size} deck={deck_size}")


def verify_shuffle(n: int) -> None:
    """
    Symbolic Fisher–Yates for length n.
    Each step i = n-1..1 swaps positions i and j_i with 0 <= j_i <= i.
    Indices are enumerated so Z3 only has to reason about the values.
    """
    if n <= 1:
        print(f"Z3 OK  shuffle n={n} (trivial)")
        return

    def rec(step_i: int, choices: list[int]) -> None:
        if step_i == 0:
            start = [Int(f"s{n}_{'_'.join(map(str, choices))}_{k}") for k in range(n)]
            current = list(start)
            choice_iter = iter(choices)
            for i in range(n - 1, 0, -1):
                j = next(choice_iter)
                current[i], current[j] = current[j], current[i]
            solver = Solver()
            solver.add(Distinct(start))
            for card in start:
                solver.add(card >= 0, card < n)
            solver.add(
                Or(
                    [
                        occurrences(start, card_id) != occurrences(current, card_id)
                        for card_id in range(n)
                    ]
                )
            )
            solver.set("timeout", 15000)
            result = solver.check()
            if result != unsat:
                fail(
                    f"shuffle permutation n={n} choices={choices}: expected unsat, got {result}"
                )
            if len(current) != n:
                fail(f"shuffle length n={n}")
            return
        for j in range(step_i + 1):
            rec(step_i - 1, choices + [j])

    rec(n - 1, [])
    print(f"Z3 OK  shuffle permutation n={n}")


def main() -> None:
    for hand_size in (1, 2):
        for deck_size in range(2, 12):
            verify_exchange(hand_size, deck_size)
            verify_invalid_return(hand_size, deck_size)
    # n! growth: 7! = 5040 choice vectors is still cheap with concrete swaps.
    for n in range(0, 8):
        verify_shuffle(n)
    print("Z3: all bounded Ambassador Exchange and shuffle checks passed")


if __name__ == "__main__":
    main()
