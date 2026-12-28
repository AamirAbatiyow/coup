import { beforeEach, describe, expect, it } from "vitest";
import {
  asActive,
  block,
  challenge,
  declare,
  firstHiddenId,
  hiddenCharacters,
  passBlocks,
  passChallenges,
  player,
  resetIds,
  reveal,
  startGame,
} from "./helpers.js";
import type { ActiveState } from "../src/domain/types.js";

function takeTurnIfNeeded(state: ActiveState, actorId: string): ActiveState {
  let current = state;
  while (current.phase.type === "awaiting_action" && current.phase.actorId !== actorId) {
    current = asActive(declare(current, current.phase.actorId, { kind: "income" }));
  }
  return current;
}

function ensureCoins(state: ActiveState, actorId: string, coins: number): ActiveState {
  let current = state;
  let guard = 0;
  while (player(current, actorId).coins < coins) {
    guard += 1;
    if (guard > 30) {
      throw new Error("coin loop");
    }
    if (current.phase.type !== "awaiting_action") {
      throw new Error(`unexpected ${current.phase.type}`);
    }
    current = asActive(declare(current, current.phase.actorId, { kind: "income" }));
  }
  return takeTurnIfNeeded(current, actorId);
}

describe("blocks", () => {
  beforeEach(() => resetIds());

  it("keeps assassination coins when the target blocks with Contessa", () => {
    let state = startGame(["A", "B", "C"], 15);
    state = ensureCoins(state, "p0", 3);
    const coinsBefore = player(state, "p0").coins;
    state = asActive(declare(state, "p0", { kind: "assassinate", targetId: "p1" }));
    state = asActive(passChallenges(state));
    expect(state.phase.type).toBe("block_window");
    state = asActive(block(state, "p1", "contessa"));
    state = asActive(passChallenges(state));
    expect(player(state, "p0").coins).toBe(coinsBefore - 3);
    expect(hiddenCharacters(state, "p1")).toHaveLength(2);
  });

  it("steal takes min(2, target coins) if unblocked", () => {
    let state = startGame(["A", "B", "C"], 15);
    const targetCoins = player(state, "p1").coins;
    state = asActive(declare(state, "p0", { kind: "steal", targetId: "p1" }));
    state = asActive(passChallenges(state));
    expect(state.phase.type).toBe("block_window");
    state = asActive(passBlocks(state));
    const stolen = Math.min(2, targetCoins);
    expect(player(state, "p1").coins).toBe(targetCoins - stolen);
    expect(player(state, "p0").coins).toBe(2 + stolen);
  });

  it("ambassador can block steal", () => {
    let state = startGame(["A", "B", "C"], 15);
    const targetCoins = player(state, "p1").coins;
    const actorCoins = player(state, "p0").coins;
    state = asActive(declare(state, "p0", { kind: "steal", targetId: "p1" }));
    state = asActive(passChallenges(state));
    state = asActive(block(state, "p1", "ambassador"));
    state = asActive(passChallenges(state));
    expect(player(state, "p1").coins).toBe(targetCoins);
    expect(player(state, "p0").coins).toBe(actorCoins);
  });

  it("failed contessa bluff still loses to the assassination", () => {
    let state = startGame(["A", "B", "C"], 18);
    const targetHasContessa = hiddenCharacters(state, "p1").includes("Contessa");
    state = ensureCoins(state, "p0", 3);
    state = asActive(declare(state, "p0", { kind: "assassinate", targetId: "p1" }));
    state = asActive(passChallenges(state));
    state = asActive(block(state, "p1", "contessa"));
    if (targetHasContessa) {
      state = asActive(passChallenges(state));
      expect(hiddenCharacters(state, "p1")).toHaveLength(2);
      return;
    }
    state = asActive(challenge(state, "p0"));
    if (state.phase.type === "awaiting_influence_loss") {
      state = asActive(reveal(state, "p1", firstHiddenId(state, "p1")));
    }
    if (state.phase.type === "awaiting_influence_loss") {
      state = asActive(reveal(state, "p1", firstHiddenId(state, "p1")));
    }
    expect(hiddenCharacters(state, "p1")).toHaveLength(0);
  });
});
