import { describe, expect, it } from "vitest";
import { reconstructKeyBluffs } from "../src/domain/bluffs.js";
import { applyCommand } from "../src/domain/engine.js";
import { projectGame, projectPublic } from "../src/domain/project.js";
import { THREE, newGame, passAll, rigHands } from "./helpers.js";

function finishByCoup(state: ReturnType<typeof newGame>) {
  let next = state;
  let guard = 0;
  while (next.phase.type !== "GameOver") {
    if (guard++ > 80) {
      throw new Error("finishByCoup exceeded guard");
    }
    if (next.phase.type === "AwaitingInfluenceLoss") {
      next = applyCommand(next, next.phase.playerId, {
        type: "LoseInfluence",
        cardIndex: 0,
      });
      continue;
    }
    if (next.phase.type === "AwaitingExchangeSelection") {
      const exchangerId = next.phase.playerId;
      const player = next.players.find((p) => p.id === exchangerId);
      const keep = player ? player.influence.map((_, i) => i) : [0];
      next = applyCommand(next, exchangerId, {
        type: "Exchange",
        keepIndices: keep,
      });
      continue;
    }
    if (
      next.phase.type === "AwaitingActionResponse" ||
      next.phase.type === "AwaitingBlockResponse"
    ) {
      next = passAll(next);
      continue;
    }
    if (next.phase.type === "AwaitingAction") {
      const actorId = next.phase.playerId;
      const actor = next.players.find((p) => p.id === actorId)!;
      const target = next.players.find((p) => p.alive && p.id !== actor.id);
      if (actor.coins >= 7 && target) {
        next = applyCommand(next, actorId, {
          type: "DeclareAction",
          action: { type: "Coup", targetId: target.id },
        });
      } else {
        next = applyCommand(next, actorId, {
          type: "DeclareAction",
          action: { type: "Income" },
        });
      }
    }
  }
  return next;
}

describe("post-game unmask", () => {
  it("keeps other hands hidden until the game ends", () => {
    const state = rigHands(newGame(31), {
      a: ["Duke", "Contessa"],
      b: ["Captain", "Assassin"],
      c: ["Ambassador", "Duke"],
    });
    const view = projectGame(state, "a");
    expect(view.postGame).toBeNull();
    expect(view.players.find((p) => p.id === "b")?.influence).toBeUndefined();
    expect(JSON.stringify(view)).not.toContain("Assassin");
  });

  it("marks an unchallenged Duke tax without Duke as a stood bluff", () => {
    let state = rigHands(newGame(32), {
      a: ["Ambassador", "Contessa"],
      b: ["Captain", "Assassin"],
      c: ["Duke", "Captain"],
    });
    state = applyCommand(state, "a", {
      type: "DeclareAction",
      action: { type: "Tax" },
    });
    state = passAll(state);
    const bluffs = reconstructKeyBluffs(state);
    expect(bluffs).toEqual(
      expect.arrayContaining([
        expect.objectContaining({
          playerId: "a",
          claim: "Duke",
          via: "action",
          heldClaim: false,
          outcome: "stood",
        }),
      ]),
    );
  });

  it("marks a failed Duke claim as a caught bluff", () => {
    let state = rigHands(newGame(33), {
      a: ["Ambassador", "Contessa"],
      b: ["Captain", "Assassin"],
      c: ["Duke", "Captain"],
    });
    state = applyCommand(state, "a", {
      type: "DeclareAction",
      action: { type: "Tax" },
    });
    state = applyCommand(state, "b", { type: "Challenge" });
    expect(state.phase.type).toBe("AwaitingInfluenceLoss");
    const bluffs = reconstructKeyBluffs(state);
    expect(bluffs).toEqual(
      expect.arrayContaining([
        expect.objectContaining({
          playerId: "a",
          claim: "Duke",
          heldClaim: false,
          challengedById: "b",
          outcome: "caught",
        }),
      ]),
    );
  });

  it("reveals every remaining hand and key bluffs only at game over", () => {
    let state = rigHands(newGame(34, THREE), {
      a: ["Ambassador", "Contessa"],
      b: ["Captain", "Assassin"],
      c: ["Duke", "Captain"],
    });
    state = applyCommand(state, "a", {
      type: "DeclareAction",
      action: { type: "Tax" },
    });
    state = passAll(state);
    state = finishByCoup(state);
    expect(state.phase.type).toBe("GameOver");

    const view = projectGame(state, "b");
    expect(view.seed).toBe(34);
    expect(view.postGame).not.toBeNull();
    expect(view.postGame?.bluffs.some((bluff) => bluff.claim === "Duke")).toBe(
      true,
    );
    for (const player of state.players) {
      const projected = view.players.find((p) => p.id === player.id);
      expect(projected?.influence).toEqual(
        player.influence.map((card) => card.character),
      );
    }

    const publicView = projectPublic(state);
    expect(publicView.postGame?.seats).toHaveLength(3);
    expect(
      publicView.players.every((player) => Array.isArray(player.influence)),
    ).toBe(true);
  });
});
