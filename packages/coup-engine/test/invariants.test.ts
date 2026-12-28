import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { apply } from "../src/apply.js";
import { checkInvariants } from "../src/invariants.js";
import { legalMoves } from "../src/legalMoves.js";
import { createRng } from "../src/rng.js";
import { setupGame, threePlayerBase } from "./helpers.js";

describe("invariants", () => {
  it("holds on a fresh setup and after every listed legal move", () => {
    const rng = createRng(3);
    let state = setupGame(threePlayerBase());
    assert.equal(checkInvariants(state), undefined);
    for (const move of legalMoves(state)) {
      const result = apply(state, move.playerId, move.command, rng);
      assert.equal(result.ok, true);
      if (result.ok) {
        assert.equal(checkInvariants(result.state), undefined);
      }
    }
  });
});
