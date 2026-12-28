import { beforeEach, describe, expect, it } from "vitest";
import { applyCommand } from "../src/domain/engine.js";
import {
  asActive,
  block,
  cid,
  declare,
  expectReject,
  firstHiddenId,
  hiddenCharacters,
  passWindow,
  player,
  resetIds,
  reveal,
  startGame,
} from "./helpers.js";

function farmUntil(state: ReturnType<typeof startGame>, playerId: string, coins: number) {
  let current = state;
  let guard = 0;
  while (player(current, playerId).coins < coins) {
    guard += 1;
    if (guard > 40) {
      throw new Error("coin farm exceeded guard");
    }
    if (current.phase.type !== "awaiting_action") {
      throw new Error(`unexpected phase ${current.phase.type} while farming`);
    }
    const actor = current.phase.actorId;
    if (player(current, actor).coins >= 10) {
      current = asActive(declare(current, actor, { kind: "coup", targetId: actor === "p0" ? "p1" : "p0" }));
      if (current.phase.type === "awaiting_influence_loss") {
        current = asActive(reveal(current, current.phase.playerId, firstHiddenId(current, current.phase.playerId)));
      }
      continue;
    }
    current = asActive(declare(current, actor, { kind: "income" }));
  }
  while (current.phase.type === "awaiting_action" && current.phase.actorId !== playerId) {
    current = asActive(declare(current, current.phase.actorId, { kind: "income" }));
  }
  return current;
}

describe("general actions", () => {
  beforeEach(() => resetIds());

  it("income gives 1 coin and advances the turn", () => {
    let state = startGame(["A", "B", "C"], 11);
    state = asActive(declare(state, "p0", { kind: "income" }));
    expect(player(state, "p0").coins).toBe(3);
    expect(state.phase).toEqual({ type: "awaiting_action", actorId: "p1" });
  });

  it("foreign aid gives 2 coins if nobody blocks", () => {
    let state = startGame(["A", "B", "C"], 11);
    state = asActive(declare(state, "p0", { kind: "foreign_aid" }));
    expect(state.phase.type).toBe("block_window");
    state = asActive(passWindow(state));
    expect(player(state, "p0").coins).toBe(4);
    expect(state.phase).toEqual({ type: "awaiting_action", actorId: "p1" });
  });

  it("duke block stops foreign aid", () => {
    let state = startGame(["A", "B", "C"], 11);
    state = asActive(declare(state, "p0", { kind: "foreign_aid" }));
    state = asActive(block(state, "p1", "duke"));
    expect(state.phase.type).toBe("challenge_window");
    state = asActive(passWindow(state));
    expect(player(state, "p0").coins).toBe(2);
    expect(state.phase).toEqual({ type: "awaiting_action", actorId: "p1" });
  });

  it("coup costs 7 and forces an influence loss", () => {
    let state = farmUntil(startGame(["A", "B", "C"], 5), "p0", 7);
    const coinsBefore = player(state, "p0").coins;
    const hiddenBefore = hiddenCharacters(state, "p1").length;
    state = asActive(declare(state, "p0", { kind: "coup", targetId: "p1" }));
    expect(player(state, "p0").coins).toBe(coinsBefore - 7);
    if (state.phase.type === "awaiting_influence_loss") {
      expect(state.phase.playerId).toBe("p1");
      state = asActive(reveal(state, "p1", firstHiddenId(state, "p1")));
    }
    expect(hiddenCharacters(state, "p1").length).toBe(hiddenBefore - 1);
    expect(state.phase).toEqual({ type: "awaiting_action", actorId: "p1" });
  });

  it("requires coup at 10 or more coins", () => {
    let state = farmUntil(startGame(["A", "B", "C"], 9), "p0", 10);
    expectReject(
      applyCommand(state, {
        type: "declare_action",
        commandId: cid(),
        actorId: "p0",
        action: { kind: "income" },
      }),
      "must_coup",
    );
  });

  it("rejects acting out of turn", () => {
    const state = startGame(["A", "B"], 2);
    expectReject(
      applyCommand(state, {
        type: "declare_action",
        commandId: cid(),
        actorId: "p1",
        action: { kind: "income" },
      }),
      "not_your_turn",
    );
  });

  it("rejects coup without 7 coins", () => {
    const state = startGame(["A", "B", "C"], 2);
    expectReject(
      applyCommand(state, {
        type: "declare_action",
        commandId: cid(),
        actorId: "p0",
        action: { kind: "coup", targetId: "p1" },
      }),
      "cannot_afford",
    );
  });
});
