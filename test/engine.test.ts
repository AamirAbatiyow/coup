import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { applyCommand, legalCommands, startGame } from "../src/shared/engine.ts";
import { buildSnapshot, hiddenCardIdsForViewer } from "../src/shared/snapshot.ts";
import type { GameState } from "../src/shared/types.ts";

function seats(count: number) {
  return Array.from({ length: count }, (_, index) => ({
    id: `p${index + 1}`,
    name: `P${index + 1}`,
  }));
}

function mustApply(state: GameState, playerId: string, command: Parameters<typeof applyCommand>[2]) {
  const result = applyCommand(state, playerId, command);
  if (!result.ok) {
    throw new Error(result.message);
  }
  assert.equal(result.ok, true);
  return result.state;
}

describe("coup engine", () => {
  it("starts a two-player game with the first player on 1 coin", () => {
    const state = startGame(seats(2), 7);
    assert.equal(state.players[0]?.coins, 1);
    assert.equal(state.players[1]?.coins, 2);
    assert.equal(state.phase.kind, "awaiting_action");
    assert.equal(state.deck.length, 11);
  });

  it("rejects out-of-turn income", () => {
    const state = startGame(seats(3), 11);
    const result = applyCommand(state, "p2", { type: "action", action: "income" });
    assert.equal(result.ok, false);
    if (!result.ok) {
      assert.equal(result.code, "not_your_turn");
    }
  });

  it("opens a response window after tax and resolves when everyone passes", () => {
    let state = startGame(seats(3), 21);
    state = mustApply(state, "p1", { type: "action", action: "tax" });
    assert.equal(state.phase.kind, "awaiting_response");
    state = mustApply(state, "p2", { type: "pass" });
    state = mustApply(state, "p3", { type: "pass" });
    assert.equal(state.players[0]?.coins, 5);
    assert.equal(state.phase.kind, "awaiting_action");
  });

  it("lets a truthful duke survive a challenge", () => {
    let state = startGame(seats(2), 3);
    const actor = state.players[0];
    assert.ok(actor);
    if (!actor.hand.some((card) => card.character === "duke")) {
      actor.hand[0] = { id: "forced_duke", character: "duke" };
    }
    state = mustApply(state, "p1", { type: "action", action: "tax" });
    state = mustApply(state, "p2", { type: "challenge" });
    if (state.phase.kind === "awaiting_influence_loss") {
      const loserId = state.phase.playerId;
      const loser = state.players.find((player) => player.id === loserId);
      const card = loser?.hand[0];
      assert.ok(card);
      state = mustApply(state, loserId, { type: "lose_influence", cardId: card.id });
    }
    assert.equal(state.players[0]?.coins, 4);
  });

  it("does not put opponent hidden cards or deck cards in a player snapshot", () => {
    const state = startGame(seats(3), 99);
    const snapshot = buildSnapshot(
      {
        code: "ABCD",
        hostId: "p1",
        started: true,
        seats: seats(3).map((seat) => ({ ...seat, connected: true })),
        game: state,
      },
      "p1",
      "player",
    );
    const raw = JSON.stringify(snapshot);
    for (const id of hiddenCardIdsForViewer(state, "p1")) {
      assert.equal(raw.includes(id), false, id);
    }
    assert.equal(legalCommands(state, "p1").length > 0, true);
  });
});
