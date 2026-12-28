import { describe, expect, it, beforeEach } from "vitest";
import { applyCommand } from "../src/domain/engine.js";
import { DECK_SIZE, buildDeck } from "../src/domain/deck.js";
import { checkInvariants } from "../src/domain/invariants.js";
import {
  cid,
  expectReject,
  lobby,
  player,
  resetIds,
  startGame,
} from "./helpers.js";

describe("setup", () => {
  beforeEach(() => resetIds());

  it("builds a 15-card deck with 3 of each character", () => {
    const deck = buildDeck();
    expect(deck).toHaveLength(DECK_SIZE);
    const counts = new Map<string, number>();
    for (const card of deck) {
      counts.set(card.character, (counts.get(card.character) ?? 0) + 1);
    }
    expect([...counts.values()]).toEqual([3, 3, 3, 3, 3]);
  });

  it("rejects start with fewer than 2 players", () => {
    const state = lobby(["Aamir"]);
    expectReject(
      applyCommand(state, {
        type: "start_game",
        commandId: cid(),
        actorId: "p0",
        seed: 1,
      }),
      "not_enough_players",
    );
  });

  it("rejects a 7th player", () => {
    const state = lobby(["A", "B", "C", "D", "E", "F"]);
    expectReject(
      applyCommand(state, {
        type: "join",
        commandId: cid(),
        playerId: "p6",
        name: "G",
      }),
      "too_many_players",
    );
  });

  it("deals 2 cards and 2 coins to each player in a 3-player game", () => {
    const state = startGame(["Aamir", "Sam", "Lee"], 7);
    expect(state.players).toHaveLength(3);
    expect(state.deck).toHaveLength(9);
    for (const seated of state.players) {
      expect(seated.coins).toBe(2);
      expect(seated.influences).toHaveLength(2);
      expect(seated.influences.every((influence) => !influence.revealed)).toBe(true);
    }
    expect(checkInvariants(state)).toEqual([]);
    expect(state.phase).toEqual({ type: "awaiting_action", actorId: "p0" });
  });

  it("gives the starting player 1 coin in a two-player game", () => {
    const state = startGame(["Aamir", "Sam"], 3);
    expect(player(state, "p0").coins).toBe(1);
    expect(player(state, "p1").coins).toBe(2);
    expect(state.deck).toHaveLength(11);
  });

  it("only the host can start", () => {
    const state = lobby(["Aamir", "Sam"]);
    expectReject(
      applyCommand(state, {
        type: "start_game",
        commandId: cid(),
        actorId: "p1",
        seed: 1,
      }),
      "not_host",
    );
  });
});
