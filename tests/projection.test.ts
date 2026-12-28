import { describe, expect, it } from "vitest";
import { applyCommand } from "../src/domain/engine.js";
import { projectGame } from "../src/domain/project.js";
import { THREE, newGame, passAll, rigHands } from "./helpers.js";

describe("player-scoped projection", () => {
  it("shows only the viewer's face-down cards", () => {
    const state = rigHands(newGame(21), {
      a: ["Duke", "Contessa"],
      b: ["Captain", "Assassin"],
      c: ["Ambassador", "Duke"],
    });
    const viewA = projectGame(state, "a");
    const viewB = projectGame(state, "b");
    expect(viewA.players.find((p) => p.id === "a")?.influence).toEqual([
      "Duke",
      "Contessa",
    ]);
    expect(viewA.players.find((p) => p.id === "b")?.influence).toBeUndefined();
    expect(viewB.players.find((p) => p.id === "b")?.influence).toEqual([
      "Captain",
      "Assassin",
    ]);
    expect(viewB.players.find((p) => p.id === "a")?.influence).toBeUndefined();
    expect(viewA.seed).toBeNull();
    expect(viewA.postGame).toBeNull();
    expect(JSON.stringify(viewA)).not.toContain("card-");
    expect(viewA.deckCount).toBe(state.deck.length);
  });

  it("reveals exchange draws only to the exchanging player", () => {
    let state = rigHands(
      newGame(22),
      {
        a: ["Ambassador", "Contessa"],
        b: ["Duke", "Captain"],
        c: ["Assassin", "Duke"],
      },
      ["Captain", "Assassin"],
    );
    state = applyCommand(state, "a", {
      type: "DeclareAction",
      action: { type: "Exchange" },
    });
    state = passAll(state);
    const actorView = projectGame(state, "a");
    const otherView = projectGame(state, "b");
    expect(actorView.phase.type).toBe("AwaitingExchangeSelection");
    if (actorView.phase.type === "AwaitingExchangeSelection") {
      expect(actorView.phase.pool).toHaveLength(4);
    }
    if (otherView.phase.type === "AwaitingExchangeSelection") {
      expect(otherView.phase.pool).toBeUndefined();
    }
    expect(otherView.legal).toEqual([]);
  });

  it("does not leak hidden cards through the event feed", () => {
    const state = newGame(23, THREE);
    const view = projectGame(state, "a");
    const hidden = state.players
      .filter((p) => p.id !== "a")
      .flatMap((p) => p.influence.map((c) => c.character));
    const feed = view.events.map((e) => e.text).join("\n");
    for (const character of hidden) {
      expect(feed.includes(`dealt ${character}`)).toBe(false);
    }
    expect(feed.includes(state.deck.map((c) => c.character).join(","))).toBe(
      false,
    );
  });
});
