import { beforeEach, describe, expect, it } from "vitest";
import { projectView, viewContainsHiddenLeak } from "../src/domain/view.js";
import {
  asActive,
  declare,
  passChallenges,
  resetIds,
  startGame,
} from "./helpers.js";

describe("player views", () => {
  beforeEach(() => resetIds());

  it("never leaks another player's hidden cards or deck order", () => {
    const state = startGame(["A", "B", "C"], 44);
    for (const viewer of ["p0", "p1", "p2", null] as const) {
      const view = projectView(state, viewer);
      expect(viewContainsHiddenLeak(view, state, viewer)).toBeNull();
      const json = JSON.stringify(view);
      expect(json.includes('"deck"')).toBe(false);
      if (viewer) {
        const own = state.players.find((player) => player.id === viewer)!;
        for (const influence of own.influences) {
          expect(json.includes(influence.card.character)).toBe(true);
        }
      }
    }
  });

  it("hides exchange draws from other players", () => {
    let state = startGame(["A", "B", "C"], 33);
    state = asActive(declare(state, "p0", { kind: "exchange" }));
    state = asActive(passChallenges(state));
    expect(state.phase.type).toBe("awaiting_exchange");
    const actorView = projectView(state, "p0");
    const otherView = projectView(state, "p1");
    expect(actorView.legal.exchangePool).toHaveLength(4);
    expect(otherView.legal.exchangePool).toHaveLength(0);
    expect(viewContainsHiddenLeak(otherView, state, "p1")).toBeNull();
    expect(viewContainsHiddenLeak(actorView, state, "p0")).toBeNull();
  });
});
