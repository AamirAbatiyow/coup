/**
 * Conformance suite: Ambassador Exchange and Fisher–Yates shuffle
 * against the real `@coup/engine` implementation.
 *
 * Edge cases covered:
 *   - 1-card (1-influence) hand
 *   - 2-card hand
 *   - duplicate roles in hand + draw
 *   - invalid card ids / invalid indices (ids not in the exchange pool)
 *   - duplicate return ids
 *   - returning another player's card, a revealed card, or a remaining-deck card
 *   - shuffle permutation on the real RNG shuffle
 */
import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
  apply,
  collectAllCards,
  createGameFromSetup,
  createRng,
  shuffle,
  type Card,
  type CardId,
  type GameSetup,
  type GameState,
  type Role,
} from "@coup/engine";

const rng = createRng(17);

function setup(overrides: {
  aInfluences: Role[];
  aRevealed?: Role[];
  deck?: Role[];
}): GameState {
  const aRev = overrides.aRevealed ?? [];
  const bInf: Role[] = ["captain", "contessa"];
  const cInf: Role[] = ["assassin", "duke"];
  const used: Role[] = [...overrides.aInfluences, ...aRev, ...bInf, ...cInf];
  const pool: Role[] = [
    "duke",
    "duke",
    "duke",
    "assassin",
    "assassin",
    "assassin",
    "captain",
    "captain",
    "captain",
    "ambassador",
    "ambassador",
    "ambassador",
    "contessa",
    "contessa",
    "contessa",
  ];
  for (const role of used) {
    const index = pool.indexOf(role);
    if (index < 0) {
      throw new Error(`role ${role} overused`);
    }
    pool.splice(index, 1);
  }
  const deck = overrides.deck ?? pool;
  if (overrides.deck !== undefined) {
    const expected = [...pool].sort().join(",");
    const got = [...overrides.deck].sort().join(",");
    if (expected !== got) {
      throw new Error(`custom deck does not match remaining roles: ${got} vs ${expected}`);
    }
  }
  const setupState: GameSetup = {
    actor: "A",
    treasury: 44,
    deck,
    players: [
      {
        id: "A",
        coins: 2,
        influences: overrides.aInfluences,
        revealed: aRev,
      },
      { id: "B", coins: 2, influences: bInf },
      { id: "C", coins: 2, influences: cInf },
    ],
  };
  return createGameFromSetup(setupState);
}

function mustApply(
  state: GameState,
  player: string,
  command: Parameters<typeof apply>[2],
): GameState {
  const result = apply(state, player as GameState["actor"], command, rng);
  if (!result.ok) {
    assert.fail(`${player} ${command.kind} failed: ${result.error.code}`);
  }
  return result.state;
}

function snapshot(state: GameState): string {
  return JSON.stringify(state);
}

function ids(cards: readonly Card[]): string[] {
  return cards.map((card) => card.id).sort();
}

function beginExchange(state: GameState): GameState {
  let next = mustApply(state, "A", { kind: "exchange" });
  next = mustApply(next, "B", { kind: "pass" });
  next = mustApply(next, "C", { kind: "pass" });
  assert.equal(next.phase.kind, "awaitExchange");
  return next;
}

function player(state: GameState, id: string) {
  const found = state.players.find((entry) => entry.id === id);
  if (found === undefined) {
    throw new Error(`missing ${id}`);
  }
  return found;
}

function poolOf(state: GameState): Card[] {
  if (state.phase.kind !== "awaitExchange") {
    throw new Error("not exchanging");
  }
  return [...player(state, "A").influences, ...state.phase.drawn];
}

function assertConserved(before: GameState, after: GameState): void {
  const beforeIds = ids(collectAllCards(before));
  const afterIds = ids(collectAllCards(after));
  assert.deepEqual(afterIds, beforeIds);
}

describe("Ambassador Exchange conformance", () => {
  it("2-influence: every legal return preserves hand size, deck size, and multiset", () => {
    const start = setup({ aInfluences: ["ambassador", "duke"] });
    const exchanging = beginExchange(start);
    const pool = poolOf(exchanging);
    assert.equal(pool.length, 4);
    const deckBefore = start.deck.length;
    const revealedBefore = player(start, "A").revealed.map((card) => card.id);
    for (let i = 0; i < pool.length; i += 1) {
      for (let j = i + 1; j < pool.length; j += 1) {
        const left = pool[i];
        const right = pool[j];
        if (left === undefined || right === undefined) {
          assert.fail("missing pool card");
        }
        const after = mustApply(exchanging, "A", {
          kind: "returnCards",
          cardIds: [left.id, right.id],
        });
        assert.equal(player(after, "A").influences.length, 2);
        assert.equal(after.deck.length, deckBefore);
        assert.deepEqual(
          player(after, "A").revealed.map((card) => card.id),
          revealedBefore,
        );
        assertConserved(start, after);
        const kept = new Set(player(after, "A").influences.map((card) => card.id));
        assert.equal(kept.has(left.id), false);
        assert.equal(kept.has(right.id), false);
      }
    }
  });

  it("1-influence: every legal return keeps a single live card", () => {
    const start = setup({
      aInfluences: ["ambassador"],
      aRevealed: ["duke"],
    });
    const exchanging = beginExchange(start);
    const pool = poolOf(exchanging);
    assert.equal(pool.length, 3);
    const deckBefore = start.deck.length;
    const revealedBefore = player(exchanging, "A").revealed.map((card) => card.id);
    for (let i = 0; i < pool.length; i += 1) {
      for (let j = i + 1; j < pool.length; j += 1) {
        const left = pool[i];
        const right = pool[j];
        if (left === undefined || right === undefined) {
          assert.fail("missing pool card");
        }
        const after = mustApply(exchanging, "A", {
          kind: "returnCards",
          cardIds: [left.id, right.id],
        });
        assert.equal(player(after, "A").influences.length, 1);
        assert.equal(after.deck.length, deckBefore);
        assert.deepEqual(
          player(after, "A").revealed.map((card) => card.id),
          revealedBefore,
        );
        assertConserved(start, after);
      }
    }
  });

  it("duplicate roles in hand and draw still conserve the id multiset", () => {
    const start = setup({
      aInfluences: ["ambassador", "duke"],
      deck: [
        "duke",
        "ambassador",
        "ambassador",
        "assassin",
        "assassin",
        "captain",
        "captain",
        "contessa",
        "contessa",
      ],
    });
    const exchanging = beginExchange(start);
    if (exchanging.phase.kind !== "awaitExchange") {
      assert.fail("expected exchange");
    }
    const drawnRoles = exchanging.phase.drawn.map((card) => card.role);
    assert.deepEqual(drawnRoles, ["duke", "ambassador"]);
    const pool = poolOf(exchanging);
    const dukes = pool.filter((card) => card.role === "duke");
    const ambassadors = pool.filter((card) => card.role === "ambassador");
    assert.equal(dukes.length, 2);
    assert.equal(ambassadors.length, 2);
    const first = dukes[0];
    const second = ambassadors[0];
    if (first === undefined || second === undefined) {
      assert.fail("expected duplicate roles in the exchange pool");
    }
    const after = mustApply(exchanging, "A", {
      kind: "returnCards",
      cardIds: [first.id, second.id],
    });
    assert.equal(player(after, "A").influences.length, 2);
    assertConserved(start, after);
    const keptRoles = player(after, "A").influences.map((card) => card.role).sort();
    assert.deepEqual(keptRoles, ["ambassador", "duke"]);
  });

  it("rejects invalid indices / ids that were not drawn or held, without mutating state", () => {
    const start = setup({ aInfluences: ["ambassador", "captain"] });
    const exchanging = beginExchange(start);
    const before = snapshot(exchanging);
    const pool = poolOf(exchanging);
    const held = new Set(pool.map((card) => card.id));

    const foreign = collectAllCards(exchanging).find((card) => !held.has(card.id));
    if (foreign === undefined) {
      assert.fail("expected a card outside the pool");
    }
    const poolCard = pool[0];
    if (poolCard === undefined) {
      assert.fail("empty pool");
    }

    const cases: Array<readonly [CardId, CardId]> = [
      [foreign.id, poolCard.id],
      [poolCard.id, foreign.id],
      [foreign.id, foreign.id],
      ["card-999" as CardId, poolCard.id],
      [poolCard.id, poolCard.id],
    ];
    for (const cardIds of cases) {
      const result = apply(
        exchanging,
        "A" as GameState["actor"],
        { kind: "returnCards", cardIds },
        rng,
      );
      assert.equal(result.ok, false);
      if (!result.ok) {
        assert.equal(result.error.code, "invalidReturnCards");
      }
      assert.equal(snapshot(exchanging), before);
    }
  });

  it("rejects returning another player's card, a revealed card, or a remaining deck card", () => {
    const start = setup({
      aInfluences: ["ambassador"],
      aRevealed: ["contessa"],
    });
    const exchanging = beginExchange(start);
    const before = snapshot(exchanging);
    const pool = poolOf(exchanging);
    const poolCard = pool[0];
    if (poolCard === undefined) {
      assert.fail("empty pool");
    }
    const other = player(exchanging, "B").influences[0];
    const revealed = player(exchanging, "A").revealed[0];
    const remaining = exchanging.deck[0];
    if (other === undefined || revealed === undefined || remaining === undefined) {
      assert.fail("missing foreign cards");
    }
    for (const foreign of [other, revealed, remaining]) {
      const result = apply(
        exchanging,
        "A" as GameState["actor"],
        { kind: "returnCards", cardIds: [foreign.id, poolCard.id] },
        rng,
      );
      assert.equal(result.ok, false);
      assert.equal(snapshot(exchanging), before);
    }
  });

  it("rejects returnCards from the wrong player and outside awaitExchange", () => {
    const start = setup({ aInfluences: ["ambassador", "duke"] });
    const exchanging = beginExchange(start);
    const pool = poolOf(exchanging);
    const left = pool[0];
    const right = pool[1];
    if (left === undefined || right === undefined) {
      assert.fail("pool too small");
    }
    const wrongPlayer = apply(
      exchanging,
      "B" as GameState["actor"],
      { kind: "returnCards", cardIds: [left.id, right.id] },
      rng,
    );
    assert.equal(wrongPlayer.ok, false);
    const wrongPhase = apply(
      start,
      "A" as GameState["actor"],
      { kind: "returnCards", cardIds: [left.id, right.id] },
      rng,
    );
    assert.equal(wrongPhase.ok, false);
  });
});

describe("Fisher-Yates shuffle conformance", () => {
  it("preserves length and multiset for many seeds", () => {
    const source = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14];
    for (let seed = 0; seed < 200; seed += 1) {
      const shuffled = shuffle(source, createRng(seed));
      assert.equal(shuffled.length, source.length);
      assert.deepEqual([...shuffled].sort((a, b) => a - b), source);
    }
  });

  it("is deterministic for a fixed seed and can produce different orders", () => {
    const source = ["a", "b", "c", "d", "e"];
    const first = shuffle(source, createRng(1));
    const again = shuffle(source, createRng(1));
    assert.deepEqual(first, again);
    const orders = new Set<string>();
    for (let seed = 0; seed < 50; seed += 1) {
      orders.add(shuffle(source, createRng(seed)).join(","));
    }
    assert.equal(orders.size > 1, true);
  });
});
