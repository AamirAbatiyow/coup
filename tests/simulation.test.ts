import { describe, expect, it } from "vitest";
import { playBotGame, runSimulations } from "../src/domain/simulate.js";
import { assertInvariants } from "../src/domain/invariants.js";

describe("seeded bot simulations", () => {
  it("plays 1,000+ full games with zero crashes, deadlocks, or invariant breaks", () => {
    const results = runSimulations(1000, 1);
    expect(results).toHaveLength(1000);
    expect(results.every((r) => r.replayMatched)).toBe(true);
    const counts = new Set(results.map((r) => r.playerCount));
    expect([...counts].sort()).toEqual([2, 3, 4, 5, 6]);
  });

  it("is deterministic for the same seed", () => {
    const a = playBotGame({ seed: 12345, playerCount: 4 });
    const b = playBotGame({ seed: 12345, playerCount: 4 });
    expect(a.state.phase).toEqual(b.state.phase);
    expect(a.state.log).toEqual(b.state.log);
    expect(a.steps).toBe(b.steps);
    assertInvariants(a.state);
  });
});
