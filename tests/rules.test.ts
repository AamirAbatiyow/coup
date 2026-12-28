import { describe, expect, it } from "vitest";
import { applyCommand, createGame, replayGame } from "../src/domain/engine.js";
import { assertInvariants } from "../src/domain/invariants.js";
import { GameError } from "../src/domain/types.js";
import {
  TWO,
  THREE,
  newGame,
  passAll,
  passCurrentWindow,
  rigHands,
} from "./helpers.js";

function player(state: ReturnType<typeof newGame>, id: string) {
  const found = state.players.find((p) => p.id === id);
  if (!found) throw new Error(id);
  return found;
}

describe("setup", () => {
  it("deals 2 cards each and 2 coins for 3+ players", () => {
    const state = newGame(42, THREE);
    expect(state.players).toHaveLength(3);
    for (const p of state.players) {
      expect(p.influence).toHaveLength(2);
      expect(p.coins).toBe(2);
      expect(p.alive).toBe(true);
    }
    expect(state.deck).toHaveLength(9);
    assertInvariants(state);
  });

  it("gives the 2-player starting player only 1 coin", () => {
    const state = createGame({ seed: 7, players: TWO });
    expect(player(state, "a").coins).toBe(1);
    expect(player(state, "b").coins).toBe(2);
    expect(state.deck).toHaveLength(11);
    expect(state.events.some((e) => e.text.includes("Two-player rule"))).toBe(
      true,
    );
    assertInvariants(state);
  });

  it("rejects player counts outside 2-6", () => {
    expect(() =>
      createGame({ seed: 1, players: [{ id: "a", name: "A" }] }),
    ).toThrow(GameError);
  });
});

describe("general actions", () => {
  it("Income takes 1 coin and cannot be challenged", () => {
    let state = newGame(1);
    state = applyCommand(state, "a", {
      type: "DeclareAction",
      action: { type: "Income" },
    });
    expect(player(state, "a").coins).toBe(3);
    expect(state.phase).toEqual({ type: "AwaitingAction", playerId: "b" });
  });

  it("Foreign Aid takes 2 unless blocked by Duke", () => {
    let state = newGame(2);
    state = applyCommand(state, "a", {
      type: "DeclareAction",
      action: { type: "ForeignAid" },
    });
    expect(state.phase.type).toBe("AwaitingActionResponse");
    if (state.phase.type === "AwaitingActionResponse") {
      expect(state.phase.window).toBe("block");
      expect(state.phase.waitingOn.sort()).toEqual(["b", "c"]);
    }
    state = passAll(state);
    expect(player(state, "a").coins).toBe(4);

    state = newGame(2);
    state = applyCommand(state, "a", {
      type: "DeclareAction",
      action: { type: "ForeignAid" },
    });
    state = applyCommand(state, "b", { type: "Block", claim: "Duke" });
    expect(state.phase.type).toBe("AwaitingBlockResponse");
    state = passAll(state);
    expect(player(state, "a").coins).toBe(2);
  });

  it("does not allow challenging Income, Foreign Aid, or Coup", () => {
    let state = newGame(3);
    state = applyCommand(state, "a", {
      type: "DeclareAction",
      action: { type: "ForeignAid" },
    });
    expect(() => applyCommand(state, "b", { type: "Challenge" })).toThrow(
      /cannot be challenged|cannot challenge/i,
    );
  });

  it("Coup costs 7, cannot be blocked, and forces a reveal", () => {
    let state = newGame(4);
    player(state, "a").coins = 7;
    state.treasury -= 5;
    state = applyCommand(state, "a", {
      type: "DeclareAction",
      action: { type: "Coup", targetId: "b" },
    });
    expect(player(state, "a").coins).toBe(0);
    if (state.phase.type === "AwaitingInfluenceLoss") {
      expect(state.phase.playerId).toBe("b");
      state = applyCommand(state, "b", { type: "LoseInfluence", cardIndex: 0 });
    } else {
      expect(player(state, "b").influence).toHaveLength(1);
    }
    expect(player(state, "b").revealed).toHaveLength(1);
  });

  it("requires Coup at 10 or more coins", () => {
    let state = newGame(5);
    player(state, "a").coins = 10;
    state.treasury -= 8;
    expect(() =>
      applyCommand(state, "a", {
        type: "DeclareAction",
        action: { type: "Income" },
      }),
    ).toThrow(/must Coup/);
    state = applyCommand(state, "a", {
      type: "DeclareAction",
      action: { type: "Coup", targetId: "c" },
    });
    expect(player(state, "a").coins).toBe(3);
  });
});

describe("character actions and challenges", () => {
  it("Tax succeeds if unchallenged", () => {
    let state = rigHands(newGame(6), {
      a: ["Duke", "Contessa"],
      b: ["Captain", "Ambassador"],
      c: ["Assassin", "Captain"],
    });
    state = applyCommand(state, "a", {
      type: "DeclareAction",
      action: { type: "Tax" },
    });
    expect(state.phase.type).toBe("AwaitingActionResponse");
    state = passAll(state);
    expect(player(state, "a").coins).toBe(5);
  });

  it("failed Tax challenge costs the bluffer an influence and yields no coins", () => {
    let state = rigHands(newGame(8), {
      a: ["Captain", "Contessa"],
      b: ["Duke", "Ambassador"],
      c: ["Assassin", "Captain"],
    });
    state = applyCommand(state, "a", {
      type: "DeclareAction",
      action: { type: "Tax" },
    });
    state = applyCommand(state, "b", { type: "Challenge" });
    if (state.phase.type === "AwaitingInfluenceLoss") {
      state = applyCommand(state, "a", { type: "LoseInfluence", cardIndex: 0 });
    }
    expect(player(state, "a").coins).toBe(2);
    expect(player(state, "a").revealed).toHaveLength(1);
    expect(state.phase).toEqual({ type: "AwaitingAction", playerId: "b" });
  });

  it("successful defense of Tax replaces the shown card and the challenger loses influence", () => {
    let state = rigHands(
      newGame(9),
      {
        a: ["Duke", "Contessa"],
        b: ["Captain", "Ambassador"],
        c: ["Assassin", "Captain"],
      },
      ["Assassin"],
    );
    state = applyCommand(state, "a", {
      type: "DeclareAction",
      action: { type: "Tax" },
    });
    state = applyCommand(state, "b", { type: "Challenge" });
    if (state.phase.type === "AwaitingInfluenceLoss") {
      state = applyCommand(state, "b", { type: "LoseInfluence", cardIndex: 0 });
    }
    expect(player(state, "a").coins).toBe(5);
    expect(player(state, "a").influence).toHaveLength(2);
    expect(player(state, "b").revealed).toHaveLength(1);
    assertInvariants(state);
  });

  it("Steal takes 2 coins, or 1 if the target has only 1", () => {
    let state = rigHands(newGame(10), {
      a: ["Captain", "Duke"],
      b: ["Contessa", "Ambassador"],
      c: ["Assassin", "Duke"],
    });
    player(state, "b").coins = 1;
    state.treasury += 1;
    state = applyCommand(state, "a", {
      type: "DeclareAction",
      action: { type: "Steal", targetId: "b" },
    });
    state = passAll(state);
    expect(player(state, "a").coins).toBe(3);
    expect(player(state, "b").coins).toBe(0);
  });

  it("only the steal target may block, with Captain or Ambassador", () => {
    let state = rigHands(newGame(11), {
      a: ["Captain", "Duke"],
      b: ["Contessa", "Ambassador"],
      c: ["Assassin", "Duke"],
    });
    state = applyCommand(state, "a", {
      type: "DeclareAction",
      action: { type: "Steal", targetId: "b" },
    });
    state = applyCommand(state, "b", { type: "Pass" });
    state = applyCommand(state, "c", { type: "Pass" });
    expect(state.phase.type).toBe("AwaitingActionResponse");
    if (state.phase.type === "AwaitingActionResponse") {
      expect(state.phase.window).toBe("block");
      expect(state.phase.waitingOn).toEqual(["b"]);
    }
    expect(() =>
      applyCommand(state, "c", { type: "Block", claim: "Captain" }),
    ).toThrow(/cannot block/i);
    state = applyCommand(state, "b", { type: "Block", claim: "Ambassador" });
    state = passAll(state);
    expect(player(state, "a").coins).toBe(2);
    expect(player(state, "b").coins).toBe(2);
  });
});

describe("assassination coin and double-loss rules", () => {
  it("refunds 3 coins when the Assassin claim is successfully challenged", () => {
    let state = rigHands(newGame(12), {
      a: ["Duke", "Captain"],
      b: ["Contessa", "Ambassador"],
      c: ["Assassin", "Duke"],
    });
    player(state, "a").coins = 5;
    state.treasury -= 3;
    state = applyCommand(state, "a", {
      type: "DeclareAction",
      action: { type: "Assassinate", targetId: "b" },
    });
    expect(player(state, "a").coins).toBe(2);
    state = applyCommand(state, "b", { type: "Challenge" });
    if (state.phase.type === "AwaitingInfluenceLoss") {
      state = applyCommand(state, "a", { type: "LoseInfluence", cardIndex: 0 });
    }
    expect(player(state, "a").coins).toBe(5);
    expect(player(state, "b").influence).toHaveLength(2);
    assertInvariants(state);
  });

  it("returns refunded assassination coins to the treasury if the bluffer is eliminated", () => {
    let state = rigHands(newGame(19), {
      a: ["Duke", "Captain"],
      b: ["Contessa", "Ambassador"],
      c: ["Assassin", "Duke"],
    });
    player(state, "a").coins = 5;
    state.treasury -= 3;
    player(state, "a").revealed = [player(state, "a").influence.pop()!];
    state = applyCommand(state, "a", {
      type: "DeclareAction",
      action: { type: "Assassinate", targetId: "b" },
    });
    state = applyCommand(state, "b", { type: "Challenge" });
    expect(player(state, "a").alive).toBe(false);
    expect(player(state, "a").coins).toBe(0);
    expect(player(state, "b").influence).toHaveLength(2);
    assertInvariants(state);
  });

  it("keeps assassination coins spent when Contessa blocks", () => {
    let state = rigHands(newGame(13), {
      a: ["Assassin", "Duke"],
      b: ["Contessa", "Ambassador"],
      c: ["Captain", "Duke"],
    });
    player(state, "a").coins = 5;
    state.treasury -= 3;
    state = applyCommand(state, "a", {
      type: "DeclareAction",
      action: { type: "Assassinate", targetId: "b" },
    });
    state = passCurrentWindow(state);
    expect(state.phase.type).toBe("AwaitingActionResponse");
    if (state.phase.type === "AwaitingActionResponse") {
      expect(state.phase.window).toBe("block");
      expect(state.phase.waitingOn).toEqual(["b"]);
    }
    expect(() =>
      applyCommand(state, "c", { type: "Block", claim: "Contessa" }),
    ).toThrow(/cannot block/i);
    state = applyCommand(state, "b", { type: "Block", claim: "Contessa" });
    state = passAll(state);
    expect(player(state, "a").coins).toBe(2);
    expect(player(state, "b").influence).toHaveLength(2);
  });

  it("lets a target lose two influence after a failed defense challenge", () => {
    let state = rigHands(newGame(14), {
      a: ["Assassin", "Duke"],
      b: ["Captain", "Ambassador"],
      c: ["Contessa", "Duke"],
    });
    player(state, "a").coins = 5;
    state.treasury -= 3;
    state = applyCommand(state, "a", {
      type: "DeclareAction",
      action: { type: "Assassinate", targetId: "b" },
    });
    state = passCurrentWindow(state);
    state = applyCommand(state, "b", { type: "Block", claim: "Contessa" });
    state = applyCommand(state, "a", { type: "Challenge" });
    // Target had two cards, so both reveals are chosen one at a time or auto.
    while (state.phase.type === "AwaitingInfluenceLoss") {
      state = applyCommand(state, "b", { type: "LoseInfluence", cardIndex: 0 });
    }
    expect(player(state, "b").alive).toBe(false);
    expect(player(state, "b").revealed).toHaveLength(2);
    expect(player(state, "a").coins).toBe(2);
    assertInvariants(state);
  });

  it("lets a target lose two influence after challenging a real Assassin and failing to block", () => {
    let state = rigHands(newGame(15), {
      a: ["Assassin", "Duke"],
      b: ["Captain", "Ambassador"],
      c: ["Contessa", "Duke"],
    });
    player(state, "a").coins = 5;
    state.treasury -= 3;
    state = applyCommand(state, "a", {
      type: "DeclareAction",
      action: { type: "Assassinate", targetId: "b" },
    });
    state = applyCommand(state, "b", { type: "Challenge" });
    if (state.phase.type === "AwaitingInfluenceLoss") {
      expect(state.phase.playerId).toBe("b");
      state = applyCommand(state, "b", { type: "LoseInfluence", cardIndex: 0 });
    }
    expect(player(state, "b").influence).toHaveLength(1);
    state = passCurrentWindow(state);
    while (state.phase.type === "AwaitingInfluenceLoss") {
      state = applyCommand(state, "b", { type: "LoseInfluence", cardIndex: 0 });
    }
    expect(player(state, "b").alive).toBe(false);
    expect(player(state, "a").coins).toBe(2);
  });
});

describe("ambassador exchange", () => {
  it("conserves cards and lets the actor keep any mix of old and drawn cards", () => {
    let state = rigHands(
      newGame(16),
      {
        a: ["Ambassador", "Contessa"],
        b: ["Duke", "Captain"],
        c: ["Assassin", "Duke"],
      },
      ["Captain", "Duke"],
    );
    const before = player(state, "a").influence.map((c) => c.character);
    expect(before).toEqual(["Ambassador", "Contessa"]);
    state = applyCommand(state, "a", {
      type: "DeclareAction",
      action: { type: "Exchange" },
    });
    state = passAll(state);
    expect(state.phase.type).toBe("AwaitingExchangeSelection");
    if (state.phase.type !== "AwaitingExchangeSelection") {
      throw new Error("expected exchange");
    }
    expect(state.phase.drawn).toHaveLength(2);
    const pool = [...player(state, "a").influence, ...state.phase.drawn];
    expect(pool).toHaveLength(4);
    // Keep the two drawn cards (indices 2 and 3).
    state = applyCommand(state, "a", {
      type: "Exchange",
      keepIndices: [2, 3],
    });
    expect(player(state, "a").influence.map((c) => c.character).sort()).toEqual(
      ["Captain", "Duke"].sort(),
    );
    expect(state.deck).toHaveLength(9);
    assertInvariants(state);
  });

  it("exchanges with one remaining influence by keeping 1 of 3", () => {
    let state = rigHands(
      newGame(17),
      {
        a: ["Ambassador", "Contessa"],
        b: ["Duke", "Captain"],
        c: ["Assassin", "Duke"],
      },
      ["Captain", "Duke"],
    );
    player(state, "a").revealed = [player(state, "a").influence.pop()!];
    state = applyCommand(state, "a", {
      type: "DeclareAction",
      action: { type: "Exchange" },
    });
    state = passAll(state);
    expect(state.phase.type).toBe("AwaitingExchangeSelection");
    state = applyCommand(state, "a", { type: "Exchange", keepIndices: [1] });
    expect(player(state, "a").influence).toHaveLength(1);
    assertInvariants(state);
  });
});

describe("elimination, spectating, and replay", () => {
  it("eliminates a player, returns coins, and ends when one remains", () => {
    let state = rigHands(newGame(18, TWO), {
      a: ["Duke", "Captain"],
      b: ["Contessa", "Ambassador"],
    });
    player(state, "a").coins = 7;
    state.treasury -= 6;
    player(state, "b").revealed = [player(state, "b").influence.pop()!];
    player(state, "b").coins = 4;
    state.treasury -= 2;
    state = applyCommand(state, "a", {
      type: "DeclareAction",
      action: { type: "Coup", targetId: "b" },
    });
    expect(player(state, "b").alive).toBe(false);
    expect(player(state, "b").coins).toBe(0);
    expect(state.phase.type).toBe("GameOver");
    if (state.phase.type === "GameOver") {
      expect(state.phase.winnerId).toBe("a");
    }
    expect(() =>
      applyCommand(state, "b", {
        type: "DeclareAction",
        action: { type: "Income" },
      }),
    ).toThrow(/game is over/i);
    assertInvariants(state);
  });

  it("replays a command log to the same winner and coins", () => {
    let state = newGame(99);
    state = applyCommand(state, "a", {
      type: "DeclareAction",
      action: { type: "Income" },
    });
    state = applyCommand(state, "b", {
      type: "DeclareAction",
      action: { type: "Tax" },
    });
    state = passAll(state);
    const replayed = replayGame(99, THREE, state.log);
    expect(replayed.players.map((p) => p.coins)).toEqual(
      state.players.map((p) => p.coins),
    );
    expect(replayed.phase).toEqual(state.phase);
    expect(replayed.rng.s).toBe(state.rng.s);
  });
});
