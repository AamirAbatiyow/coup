import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { createGame } from "../src/createGame.js";
import { hiddenCardIdsForViewer, projectStateForPlayer } from "../src/project.js";
import { createRng } from "../src/rng.js";
import { mustApply, passChallenges, pid, player, setupGame, threePlayerBase } from "./helpers.js";

describe("projectStateForPlayer", () => {
  it("never serializes other players' hidden cards or deck contents", () => {
    const state = createGame({
      playerIds: ["A", "B", "C", "D"],
      rng: createRng(99),
    });
    for (const viewer of ["A", "B", "C", "D"] as const) {
      const projected = projectStateForPlayer(state, pid(viewer));
      const json = JSON.stringify(projected);
      for (const hiddenId of hiddenCardIdsForViewer(state, pid(viewer))) {
        assert.equal(json.includes(`"${hiddenId}"`), false, `${viewer} saw ${hiddenId}`);
      }
      const own = player(state, viewer);
      for (const card of own.influences) {
        assert.equal(json.includes(`"${card.id}"`), true);
      }
    }
  });

  it("hides Exchange draws from every player except the actor", () => {
    let state = setupGame(
      threePlayerBase({ a: { influences: ["ambassador", "duke"] } }),
    );
    state = mustApply(state, "A", { kind: "exchange" });
    state = passChallenges(state);
    assert.equal(state.phase.kind, "awaitExchange");
    if (state.phase.kind !== "awaitExchange") {
      return;
    }
    const drawnIds = state.phase.drawn.map((card) => card.id);
    const actorView = JSON.stringify(projectStateForPlayer(state, pid("A")));
    const otherView = JSON.stringify(projectStateForPlayer(state, pid("B")));
    for (const id of drawnIds) {
      assert.equal(actorView.includes(`"${id}"`), true);
      assert.equal(otherView.includes(`"${id}"`), false);
    }
  });
});
