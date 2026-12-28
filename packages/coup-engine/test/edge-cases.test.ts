import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { createGame } from "../src/createGame.js";
import { legalMoves } from "../src/legalMoves.js";
import { createRng } from "../src/rng.js";
import {
  mustApply,
  mustReject,
  passAll,
  passBlocks,
  passChallenges,
  pid,
  player,
  revealIfPending,
  setupGame,
  threePlayerBase,
} from "./helpers.js";

describe("mandatory Coup at 10 or more coins", () => {
  it("rejects every non-Coup action", () => {
    const state = setupGame(
      threePlayerBase({ a: { coins: 10, influences: ["duke", "assassin"] } }),
    );
    mustReject(state, "A", { kind: "income" }, "mustCoup");
    mustReject(state, "A", { kind: "foreignAid" }, "mustCoup");
    mustReject(state, "A", { kind: "tax" }, "mustCoup");
    mustReject(state, "A", { kind: "assassinate", target: pid("B") }, "mustCoup");
    mustReject(state, "A", { kind: "steal", target: pid("B") }, "mustCoup");
    mustReject(state, "A", { kind: "exchange" }, "mustCoup");
    const after = mustApply(state, "A", { kind: "coup", target: pid("B") });
    assert.equal(after.phase.kind, "awaitLoseInfluence");
  });
});

describe("Steal amounts", () => {
  it("takes 0 from a player with 0 coins", () => {
    let state = setupGame(
      threePlayerBase({
        a: { coins: 2, influences: ["captain", "duke"] },
        b: { coins: 0, influences: ["contessa", "ambassador"] },
      }),
    );
    state = mustApply(state, "A", { kind: "steal", target: pid("B") });
    state = passChallenges(state);
    state = passBlocks(state);
    assert.equal(player(state, "A").coins, 2);
    assert.equal(player(state, "B").coins, 0);
  });

  it("takes 1 from a player with 1 coin", () => {
    let state = setupGame(
      threePlayerBase({
        a: { coins: 2, influences: ["captain", "duke"] },
        b: { coins: 1, influences: ["contessa", "ambassador"] },
      }),
    );
    state = mustApply(state, "A", { kind: "steal", target: pid("B") });
    state = passChallenges(state);
    state = passBlocks(state);
    assert.equal(player(state, "A").coins, 3);
    assert.equal(player(state, "B").coins, 0);
  });

  it("takes 2 from a player with 2 or more coins", () => {
    let state = setupGame(
      threePlayerBase({
        a: { coins: 2, influences: ["captain", "duke"] },
        b: { coins: 4, influences: ["contessa", "ambassador"] },
      }),
    );
    state = mustApply(state, "A", { kind: "steal", target: pid("B") });
    state = passChallenges(state);
    state = passBlocks(state);
    assert.equal(player(state, "A").coins, 4);
    assert.equal(player(state, "B").coins, 2);
  });
});

describe("Assassinate coin timing and double loss", () => {
  it("deducts 3 immediately and refunds a successful challenge", () => {
    let state = setupGame(
      threePlayerBase({
        a: { coins: 5, influences: ["duke", "captain"] },
        b: { coins: 2, influences: ["contessa", "ambassador"] },
      }),
    );
    state = mustApply(state, "A", { kind: "assassinate", target: pid("B") });
    assert.equal(player(state, "A").coins, 2);
    state = mustApply(state, "B", { kind: "challenge" });
    state = mustApply(state, "A", { kind: "concede" });
    assert.equal(player(state, "A").coins, 5);
    state = revealIfPending(state, "A");
    assert.equal(player(state, "A").influences.length, 1);
    assert.equal(player(state, "B").influences.length, 2);
  });

  it("does not refund when Contessa blocks", () => {
    let state = setupGame(
      threePlayerBase({
        a: { coins: 5, influences: ["assassin", "duke"] },
        b: { coins: 2, influences: ["contessa", "ambassador"] },
      }),
    );
    state = mustApply(state, "A", { kind: "assassinate", target: pid("B") });
    state = passChallenges(state);
    assert.equal(state.phase.kind, "awaitBlock");
    state = mustApply(state, "B", { kind: "block", role: "contessa" });
    state = passChallenges(state);
    assert.equal(player(state, "A").coins, 2);
    assert.equal(player(state, "B").influences.length, 2);
  });

  it("double-kills a target who challenges Assassinate and loses", () => {
    let state = setupGame(
      threePlayerBase({
        a: { coins: 5, influences: ["assassin", "duke"] },
        b: { coins: 2, influences: ["captain", "ambassador"] },
      }),
    );
    state = mustApply(state, "A", { kind: "assassinate", target: pid("B") });
    state = mustApply(state, "B", { kind: "challenge" });
    state = mustApply(state, "A", { kind: "prove", influenceIndex: 0 });
    assert.equal(state.phase.kind, "awaitLoseInfluence");
    state = mustApply(state, "B", { kind: "reveal", influenceIndex: 0 });
    assert.equal(player(state, "B").influences.length, 1);
    state = passChallenges(state);
    state = passBlocks(state);
    assert.equal(player(state, "B").influences.length, 0);
    assert.notEqual(state.phase.kind, "awaitLoseInfluence");
    assert.equal(player(state, "A").coins, 2);
  });

  it("eliminates a 1-influence target who challenges and loses, with no second prompt", () => {
    let state = setupGame(
      threePlayerBase({
        a: { coins: 5, influences: ["assassin", "duke"] },
        b: {
          coins: 2,
          influences: ["captain"],
          revealed: ["ambassador"],
        },
      }),
    );
    state = mustApply(state, "A", { kind: "assassinate", target: pid("B") });
    state = mustApply(state, "B", { kind: "challenge" });
    state = mustApply(state, "A", { kind: "prove", influenceIndex: 0 });
    assert.equal(player(state, "B").influences.length, 0);
    assert.notEqual(state.phase.kind, "awaitLoseInfluence");
    assert.equal(player(state, "B").coins, 0);
  });
});

describe("challenging a block", () => {
  it("Foreign Aid, Duke block, successful challenge lets Foreign Aid resolve", () => {
    let state = setupGame(threePlayerBase({ a: { coins: 2 } }));
    state = mustApply(state, "A", { kind: "foreignAid" });
    state = mustApply(state, "B", { kind: "block", role: "duke" });
    state = mustApply(state, "A", { kind: "challenge" });
    state = mustApply(state, "B", { kind: "concede" });
    state = revealIfPending(state, "B");
    assert.equal(player(state, "A").coins, 4);
    assert.equal(player(state, "B").influences.length, 1);
  });

  it("Steal, Ambassador block, successful challenge lets the steal resolve", () => {
    let state = setupGame(
      threePlayerBase({
        a: { coins: 2, influences: ["captain", "duke"] },
        b: { coins: 4, influences: ["contessa", "duke"] },
      }),
    );
    state = mustApply(state, "A", { kind: "steal", target: pid("B") });
    state = passChallenges(state);
    state = mustApply(state, "B", { kind: "block", role: "ambassador" });
    state = mustApply(state, "A", { kind: "challenge" });
    state = mustApply(state, "B", { kind: "concede" });
    state = revealIfPending(state, "B");
    assert.equal(player(state, "A").coins, 4);
    assert.equal(player(state, "B").coins, 2);
  });

  it("Steal, Captain block, failed challenge cancels the steal", () => {
    let state = setupGame(
      threePlayerBase({
        a: { coins: 2, influences: ["captain", "duke"] },
        b: { coins: 4, influences: ["captain", "contessa"] },
      }),
    );
    state = mustApply(state, "A", { kind: "steal", target: pid("B") });
    state = passChallenges(state);
    state = mustApply(state, "B", { kind: "block", role: "captain" });
    state = mustApply(state, "A", { kind: "challenge" });
    state = mustApply(state, "B", { kind: "prove", influenceIndex: 0 });
    if (state.phase.kind === "awaitLoseInfluence") {
      state = mustApply(state, "A", { kind: "reveal", influenceIndex: 0 });
    }
    assert.equal(player(state, "A").coins, 2);
    assert.equal(player(state, "B").coins, 4);
  });

  it("Assassinate, Contessa block, failed Contessa challenge still spends the fee", () => {
    let state = setupGame(
      threePlayerBase({
        a: { coins: 5, influences: ["assassin", "duke"] },
        b: { coins: 2, influences: ["captain", "ambassador"] },
      }),
    );
    state = mustApply(state, "A", { kind: "assassinate", target: pid("B") });
    state = passChallenges(state);
    state = mustApply(state, "B", { kind: "block", role: "contessa" });
    state = mustApply(state, "A", { kind: "challenge" });
    state = mustApply(state, "B", { kind: "concede" });
    state = revealIfPending(state, "B");
    assert.equal(player(state, "A").coins, 2);
    assert.equal(player(state, "B").influences.length, 0);
  });
});

describe("Ambassador Exchange", () => {
  it("draws 2 and returns 2 with 2 live influences", () => {
    let state = setupGame(
      threePlayerBase({ a: { influences: ["ambassador", "duke"] } }),
    );
    const deckBefore = state.deck.length;
    state = mustApply(state, "A", { kind: "exchange" });
    state = passChallenges(state);
    assert.equal(state.phase.kind, "awaitExchange");
    if (state.phase.kind !== "awaitExchange") {
      return;
    }
    assert.equal(state.phase.drawn.length, 2);
    assert.equal(state.deck.length, deckBefore - 2);
    const pool = [...player(state, "A").influences, ...state.phase.drawn];
    const first = pool[0];
    const second = pool[1];
    if (first === undefined || second === undefined) {
      assert.fail("exchange pool too small");
    }
    state = mustApply(state, "A", {
      kind: "returnCards",
      cardIds: [first.id, second.id],
    });
    assert.equal(player(state, "A").influences.length, 2);
    assert.equal(state.deck.length, deckBefore);
  });

  it("draws 2 and returns 2 with 1 live influence", () => {
    let state = setupGame(
      threePlayerBase({
        a: { influences: ["ambassador"], revealed: ["duke"] },
      }),
    );
    const deckBefore = state.deck.length;
    state = mustApply(state, "A", { kind: "exchange" });
    state = passChallenges(state);
    assert.equal(state.phase.kind, "awaitExchange");
    if (state.phase.kind !== "awaitExchange") {
      return;
    }
    const pool = [...player(state, "A").influences, ...state.phase.drawn];
    assert.equal(pool.length, 3);
    const first = pool[0];
    const second = pool[1];
    if (first === undefined || second === undefined) {
      assert.fail("exchange pool too small");
    }
    state = mustApply(state, "A", {
      kind: "returnCards",
      cardIds: [first.id, second.id],
    });
    assert.equal(player(state, "A").influences.length, 1);
    assert.equal(state.deck.length, deckBefore);
  });
});

describe("duplicate responses", () => {
  it("first challenge wins and later duplicates are rejected", () => {
    let state = setupGame(threePlayerBase());
    state = mustApply(state, "A", { kind: "tax" });
    state = mustApply(state, "B", { kind: "challenge" });
    mustReject(state, "C", { kind: "challenge" }, "wrongPhase");
    mustReject(state, "B", { kind: "pass" }, "wrongPhase");
  });

  it("rejects a second pass from the same player", () => {
    let state = setupGame(threePlayerBase());
    state = mustApply(state, "A", { kind: "tax" });
    state = mustApply(state, "B", { kind: "pass" });
    mustReject(state, "B", { kind: "pass" }, "alreadyResponded");
  });

  it("first block wins and a second block is rejected", () => {
    let state = setupGame(threePlayerBase());
    state = mustApply(state, "A", { kind: "foreignAid" });
    state = mustApply(state, "B", { kind: "block", role: "duke" });
    mustReject(state, "C", { kind: "block", role: "duke" }, "wrongPhase");
  });
});

describe("eliminated players", () => {
  it("cannot act, challenge, block, or be targeted", () => {
    let state = setupGame(
      threePlayerBase({
        b: { coins: 0, influences: [], revealed: ["captain", "contessa"] },
        a: { coins: 2, influences: ["duke", "assassin"] },
      }),
    );
    mustReject(state, "B", { kind: "income" }, "eliminated");
    mustReject(state, "A", { kind: "coup", target: pid("B") }, "invalidTarget");
    mustReject(state, "A", { kind: "steal", target: pid("B") }, "invalidTarget");
    state = mustApply(state, "A", { kind: "tax" });
    mustReject(state, "B", { kind: "challenge" }, "eliminated");
    state = passChallenges(state);
    state = mustApply(state, "C", { kind: "income" });
    state = mustApply(state, "A", { kind: "foreignAid" });
    mustReject(state, "B", { kind: "block", role: "duke" }, "eliminated");
  });
});

describe("unchallengeable actions", () => {
  it("rejects challenges against Income and Coup", () => {
    let state = setupGame(threePlayerBase({ a: { coins: 7 } }));
    state = mustApply(state, "A", { kind: "income" });
    mustReject(state, "B", { kind: "challenge" }, "wrongPhase");
    state = setupGame(threePlayerBase({ a: { coins: 7 } }));
    state = mustApply(state, "A", { kind: "coup", target: pid("B") });
    mustReject(state, "C", { kind: "challenge" }, "wrongPhase");
    mustReject(state, "B", { kind: "block", role: "contessa" }, "wrongPhase");
  });
});

describe("two-player setup and opening deal", () => {
  it("gives the starting player 1 coin in a two-player game", () => {
    const state = createGame({
      playerIds: ["A", "B"],
      rng: createRng(7),
      startingPlayerId: "A",
    });
    assert.equal(player(state, "A").coins, 1);
    assert.equal(player(state, "B").coins, 2);
    assert.equal(state.deck.length, 11);
  });

  it("lists only legal opening moves", () => {
    const state = setupGame(threePlayerBase({ a: { coins: 2 } }));
    const kinds = new Set(legalMoves(state).map((move) => move.command.kind));
    assert.equal(kinds.has("income"), true);
    assert.equal(kinds.has("coup"), false);
  });
});
