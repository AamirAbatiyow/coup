import { beforeEach, describe, expect, it } from "vitest";
import { applyCommand } from "../src/domain/engine.js";
import { checkInvariants } from "../src/domain/invariants.js";
import {
  asActive,
  cid,
  declare,
  passChallenges,
  player,
  resetIds,
  startGame,
} from "./helpers.js";

describe("exchange", () => {
  beforeEach(() => resetIds());

  it("draws 2, keeps 2, and returns 2", () => {
    let state = startGame(["A", "B", "C"], 33);
    state = asActive(declare(state, "p0", { kind: "exchange" }));
    state = asActive(passChallenges(state));
    expect(state.phase.type).toBe("awaiting_exchange");
    if (state.phase.type !== "awaiting_exchange") {
      throw new Error("expected exchange");
    }
    const hidden = player(state, "p0")
      .influences.filter((influence) => !influence.revealed)
      .map((influence) => influence.card.id);
    const pool = [...hidden, ...state.phase.drawn.map((card) => card.id)];
    const result = applyCommand(state, {
      type: "complete_exchange",
      commandId: cid(),
      actorId: "p0",
      returnCardIds: pool.slice(2),
    });
    expect(result.ok).toBe(true);
    if (!result.ok) {
      return;
    }
    state = asActive(result.state);
    expect(checkInvariants(state)).toEqual([]);
    expect(
      player(state, "p0")
        .influences.map((influence) => influence.card.id)
        .sort(),
    ).toEqual(pool.slice(0, 2).sort());
    expect(state.phase).toEqual({ type: "awaiting_action", actorId: "p1" });
  });
});
