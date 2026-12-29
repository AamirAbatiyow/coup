"""Deterministic 15-card partitions for TypeScript engine fixtures."""

from __future__ import annotations

ROLES = ("duke", "assassin", "captain", "ambassador", "contessa")
COPIES = 3


def standard_multiset() -> list[str]:
    cards: list[str] = []
    for role in ROLES:
        cards.extend([role] * COPIES)
    return cards


def take(pool: list[str], count: int, prefer: list[str] | None = None) -> list[str]:
    chosen: list[str] = []
    if prefer:
        for role in prefer:
            if len(chosen) >= count:
                break
            if role in pool:
                pool.remove(role)
                chosen.append(role)
    while len(chosen) < count:
        if not pool:
            raise RuntimeError("card pool exhausted")
        chosen.append(pool.pop(0))
    return chosen


def partition_for_counts(
    live: list[int],
    revealed: list[int],
    drawn: int = 0,
    prefer_live: list[list[str]] | None = None,
) -> dict[str, object]:
    pool = standard_multiset()
    players = []
    for i, (lv, rv) in enumerate(zip(live, revealed)):
        prefer = prefer_live[i] if prefer_live is not None else None
        influences = take(pool, lv, prefer)
        rev = take(pool, rv)
        players.append({"influences": influences, "revealed": rev})
    drawn_cards = take(pool, drawn)
    deck = list(pool)
    total = sum(live) + sum(revealed) + drawn + len(deck)
    if total != 15:
        raise RuntimeError(f"card partition size {total} != 15")
    return {"players": players, "deck": deck, "drawn": drawn_cards}
