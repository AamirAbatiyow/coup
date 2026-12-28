import { describe, expect, it } from "vitest";
import { parseCardId, parsePlayerId } from "./ids.js";
import { allCards, applyCommand, createGame, legalCommands } from "./engine.js";
import { mulberry32 } from "./rng.js";
import type { Card, Character, GameCommand, GameState } from "./types.js";
import { viewFor } from "./view.js";

const p1 = parsePlayerId("p1");
const p2 = parsePlayerId("p2");
const p3 = parsePlayerId("p3");

function card(n: number, character: Character): Card {
  return { id: parseCardId(`c${n}`), character, revealed: false };
}

function stackedDeck(order: Character[]): Card[] {
  if (order.length !== 15) {
    throw new Error("Need 15 characters");
  }
  return order.map((character, index) => card(index, character));
}

function game(playerIds: Array<typeof p1>, order: Character[]): GameState {
  return createGame({
    players: playerIds.map((id) => ({ id, name: id })),
    rng: mulberry32(1),
    deck: stackedDeck(order),
  });
}

function apply(state: GameState, playerId: typeof p1, command: GameCommand): GameState {
  const result = applyCommand(state, playerId, command);
  if (!result.ok) {
    throw new Error(result.error);
  }
  return result.state;
}

function passWindow(
  state: GameState,
  kind: "awaitingChallenge" | "awaitingBlock" | "awaitingBlockChallenge",
): GameState {
  let next = state;
  while (next.phase.kind === kind) {
    const pending = next.phase.pendingPlayerIds[0];
    if (!pending) {
      break;
    }
    next = apply(next, pending, { kind: "pass" });
  }
  return next;
}

function passAll(state: GameState): GameState {
  let next = state;
  while (
    next.phase.kind === "awaitingChallenge" ||
    next.phase.kind === "awaitingBlock" ||
    next.phase.kind === "awaitingBlockChallenge"
  ) {
    next = passWindow(next, next.phase.kind);
  }
  return next;
}

function loseIfNeeded(state: GameState, cardIndex = 0): GameState {
  let next = state;
  while (next.phase.kind === "awaitingLoseInfluence") {
    const phase = next.phase;
    const player = next.players.find((item) => item.id === phase.playerId);
    const hidden = player?.cards.filter((item) => !item.revealed) ?? [];
    const chosen = hidden[cardIndex] ?? hidden[0];
    if (!player || !chosen) {
      throw new Error("No card to lose");
    }
    next = apply(next, player.id, { kind: "loseInfluence", cardId: chosen.id });
  }
  return next;
}

const THREE_PLAYER_DECK: Character[] = [
  "duke",
  "contessa",
  "captain",
  "ambassador",
  "assassin",
  "duke",
  "contessa",
  "captain",
  "ambassador",
  "assassin",
  "duke",
  "captain",
  "ambassador",
  "assassin",
  "contessa",
];

describe("setup", () => {
  it("deals 2 cards, leaves the rest in court, and gives 2 coins in a 3 player game", () => {
    const state = game([p1, p2, p3], THREE_PLAYER_DECK);
    expect(state.players.map((player) => player.coins)).toEqual([2, 2, 2]);
    expect(state.players.every((player) => player.cards.length === 2)).toBe(true);
    expect(state.court).toHaveLength(9);
    expect(allCards(state)).toHaveLength(15);
  });

  it("gives the starting player 1 coin and the other player 2 coins in a 2 player game", () => {
    const state = game([p1, p2], THREE_PLAYER_DECK);
    expect(state.players.map((player) => player.coins)).toEqual([1, 2]);
    expect(state.court).toHaveLength(11);
  });
});

describe("turn actions", () => {
  it("income adds 1 coin and advances the turn", () => {
    const state = apply(game([p1, p2, p3], THREE_PLAYER_DECK), p1, { kind: "income" });
    expect(state.players[0]?.coins).toBe(3);
    expect(state.phase).toEqual({ kind: "awaitingAction", actorId: p2 });
  });

  it("foreign aid adds 2 coins after every other living player passes", () => {
    let state = apply(game([p1, p2, p3], THREE_PLAYER_DECK), p1, { kind: "foreignAid" });
    expect(state.phase.kind).toBe("awaitingBlock");
    state = passAll(state);
    expect(state.players[0]?.coins).toBe(4);
    expect(state.actorId).toBe(p2);
  });

  it("lets any other living player block foreign aid by claiming duke", () => {
    let state = apply(game([p1, p2, p3], THREE_PLAYER_DECK), p1, { kind: "foreignAid" });
    state = apply(state, p2, { kind: "block", claim: "duke" });
    state = passAll(state);
    expect(state.players[0]?.coins).toBe(2);
    expect(state.actorId).toBe(p2);
  });

  it("tax adds 3 coins when unchallenged", () => {
    const state = passAll(apply(game([p1, p2, p3], THREE_PLAYER_DECK), p1, { kind: "tax" }));
    expect(state.players[0]?.coins).toBe(5);
  });

  it("requires coup at 10 or more coins", () => {
    let state = game([p1, p2, p3], THREE_PLAYER_DECK);
    state = {
      ...state,
      players: state.players.map((player) =>
        player.id === p1 ? { ...player, coins: 10 } : player,
      ),
    };
    expect(legalCommands(state, p1).every((command) => command.kind === "coup")).toBe(true);
    expect(applyCommand(state, p1, { kind: "income" }).ok).toBe(false);
  });

  it("coup costs 7 and forces the target to lose influence", () => {
    let state = game([p1, p2, p3], THREE_PLAYER_DECK);
    state = {
      ...state,
      players: state.players.map((player) =>
        player.id === p1 ? { ...player, coins: 7 } : player,
      ),
    };
    state = apply(state, p1, { kind: "coup", targetId: p2 });
    expect(state.players[0]?.coins).toBe(0);
    state = loseIfNeeded(state);
    expect(state.players[1]?.cards.filter((item) => item.revealed)).toHaveLength(1);
  });

  it("steal takes up to 2 coins", () => {
    let state = passWindow(
      apply(game([p1, p2, p3], THREE_PLAYER_DECK), p1, { kind: "steal", targetId: p2 }),
      "awaitingChallenge",
    );
    state = passWindow(state, "awaitingBlock");
    expect(state.players[0]?.coins).toBe(4);
    expect(state.players[1]?.coins).toBe(0);
  });

  it("steal takes 1 coin when the target has 1", () => {
    let state = game([p1, p2, p3], THREE_PLAYER_DECK);
    state = {
      ...state,
      players: state.players.map((player) =>
        player.id === p2 ? { ...player, coins: 1 } : player,
      ),
    };
    state = passWindow(apply(state, p1, { kind: "steal", targetId: p2 }), "awaitingChallenge");
    state = passWindow(state, "awaitingBlock");
    expect(state.players[0]?.coins).toBe(3);
    expect(state.players[1]?.coins).toBe(0);
  });

  it("steal takes 0 coins when the target has 0", () => {
    let state = game([p1, p2, p3], THREE_PLAYER_DECK);
    state = {
      ...state,
      players: state.players.map((player) =>
        player.id === p2 ? { ...player, coins: 0 } : player,
      ),
    };
    state = passWindow(apply(state, p1, { kind: "steal", targetId: p2 }), "awaitingChallenge");
    state = passWindow(state, "awaitingBlock");
    expect(state.players[0]?.coins).toBe(2);
    expect(state.players[1]?.coins).toBe(0);
  });
});

describe("blocks", () => {
  it("lets the steal target block with captain or ambassador", () => {
    let captain = apply(game([p1, p2, p3], THREE_PLAYER_DECK), p1, { kind: "steal", targetId: p2 });
    captain = passWindow(captain, "awaitingChallenge");
    captain = apply(captain, p2, { kind: "block", claim: "captain" });
    captain = passAll(captain);
    expect(captain.players[0]?.coins).toBe(2);
    expect(captain.players[1]?.coins).toBe(2);

    let ambassador = apply(game([p1, p2, p3], THREE_PLAYER_DECK), p1, { kind: "steal", targetId: p3 });
    ambassador = passWindow(ambassador, "awaitingChallenge");
    ambassador = apply(ambassador, p3, { kind: "block", claim: "ambassador" });
    ambassador = passAll(ambassador);
    expect(ambassador.players[0]?.coins).toBe(2);
    expect(ambassador.players[2]?.coins).toBe(2);
  });

  it("does not let a non-target block steal", () => {
    let state = apply(game([p1, p2, p3], THREE_PLAYER_DECK), p1, { kind: "steal", targetId: p2 });
    state = passWindow(state, "awaitingChallenge");
    expect(applyCommand(state, p3, { kind: "block", claim: "captain" }).ok).toBe(false);
  });

  it("keeps assassination coins spent when contessa blocks", () => {
    let state = game([p1, p2, p3], THREE_PLAYER_DECK);
    state = {
      ...state,
      players: state.players.map((player) =>
        player.id === p1 ? { ...player, coins: 3 } : player,
      ),
    };
    state = apply(state, p1, { kind: "assassinate", targetId: p2 });
    expect(state.players[0]?.coins).toBe(0);
    state = passWindow(state, "awaitingChallenge");
    state = apply(state, p2, { kind: "block", claim: "contessa" });
    state = passAll(state);
    expect(state.players[0]?.coins).toBe(0);
    expect(state.players[1]?.cards.every((item) => !item.revealed)).toBe(true);
  });
});

describe("challenges", () => {
  it("refunds assassination coins when the assassin claim is successfully challenged", () => {
    let state = game([p1, p2, p3], THREE_PLAYER_DECK);
    state = {
      ...state,
      players: state.players.map((player) =>
        player.id === p1 ? { ...player, coins: 3 } : player,
      ),
    };
    state = apply(state, p1, { kind: "assassinate", targetId: p2 });
    state = apply(state, p2, { kind: "challenge" });
    expect(state.players[0]?.coins).toBe(3);
    state = loseIfNeeded(state);
    expect(state.players[0]?.cards.filter((item) => item.revealed)).toHaveLength(1);
    expect(state.players[1]?.cards.every((item) => !item.revealed)).toBe(true);
  });

  it("replaces the proved card and makes the challenger lose influence", () => {
    let state = apply(game([p1, p2, p3], THREE_PLAYER_DECK), p1, { kind: "tax" });
    state = apply(state, p2, { kind: "challenge" });
    expect(state.phase.kind).toBe("awaitingProof");
    if (state.phase.kind !== "awaitingProof") {
      throw new Error("expected proof");
    }
    const proofCard = state.phase.matchingCardIds[0];
    if (!proofCard) {
      throw new Error("missing proof card");
    }
    const beforeCourt = state.court.length;
    state = apply(state, p1, { kind: "prove", cardId: proofCard });
    expect(state.court).toHaveLength(beforeCourt);
    expect(state.players[0]?.cards).toHaveLength(2);
    state = loseIfNeeded(state);
    expect(state.players[0]?.coins).toBe(5);
    expect(state.players[1]?.cards.filter((item) => item.revealed)).toHaveLength(1);
    expect(allCards(state)).toHaveLength(15);
  });

  it("makes a target who loses an assassination challenge lose twice if they still have influence", () => {
    const order: Character[] = [
      "assassin",
      "duke",
      "captain",
      "ambassador",
      "contessa",
      "duke",
      "captain",
      "ambassador",
      "assassin",
      "duke",
      "captain",
      "ambassador",
      "contessa",
      "assassin",
      "contessa",
    ];
    let state = game([p1, p2, p3], order);
    state = {
      ...state,
      players: state.players.map((player) =>
        player.id === p1 ? { ...player, coins: 3 } : player,
      ),
    };
    state = apply(state, p1, { kind: "assassinate", targetId: p2 });
    state = apply(state, p2, { kind: "challenge" });
    state = apply(state, p1, { kind: "prove", cardId: state.players[0]!.cards[0]!.id });
    expect(state.phase.kind).toBe("awaitingLoseInfluence");
    state = apply(state, p2, {
      kind: "loseInfluence",
      cardId: state.players[1]!.cards[0]!.id,
    });
    expect(state.phase.kind).toBe("awaitingBlock");
    state = apply(state, p2, { kind: "pass" });
    state = loseIfNeeded(state);
    expect(state.players[1]?.alive).toBe(false);
    expect(state.players[1]?.cards.every((item) => item.revealed)).toBe(true);
  });

  it("assassinates after a failed contessa bluff", () => {
    const order: Character[] = [
      "assassin",
      "duke",
      "captain",
      "ambassador",
      "duke",
      "captain",
      "ambassador",
      "assassin",
      "duke",
      "captain",
      "ambassador",
      "contessa",
      "contessa",
      "contessa",
      "assassin",
    ];
    let state = game([p1, p2, p3], order);
    state = {
      ...state,
      players: state.players.map((player) =>
        player.id === p1 ? { ...player, coins: 3 } : player,
      ),
    };
    state = apply(state, p1, { kind: "assassinate", targetId: p2 });
    state = passWindow(state, "awaitingChallenge");
    state = apply(state, p2, { kind: "block", claim: "contessa" });
    state = apply(state, p3, { kind: "challenge" });
    state = loseIfNeeded(state);
    expect(state.players[1]?.alive).toBe(false);
  });
});

describe("exchange", () => {
  it("conserves 15 cards and keeps the same influence count", () => {
    let state = passAll(apply(game([p1, p2, p3], THREE_PLAYER_DECK), p1, { kind: "exchange" }));
    expect(state.phase.kind).toBe("awaitingExchange");
    if (state.phase.kind !== "awaitingExchange") {
      throw new Error("expected exchange");
    }
    const hidden = state.players[0]!.cards.filter((item) => !item.revealed);
    const options = [...hidden, ...state.phase.drawn];
    const returned = options.slice(0, 2).map((item) => item.id);
    state = apply(state, p1, { kind: "exchangeReturn", cardIds: returned });
    expect(state.players[0]?.cards.filter((item) => !item.revealed)).toHaveLength(2);
    expect(allCards(state)).toHaveLength(15);
    expect(new Set(allCards(state).map((item) => item.id)).size).toBe(15);
  });
});

describe("windows and elimination", () => {
  it("requires every eligible player to pass and rejects a late challenge", () => {
    let state = apply(game([p1, p2, p3], THREE_PLAYER_DECK), p1, { kind: "tax" });
    state = apply(state, p2, { kind: "pass" });
    expect(state.phase.kind).toBe("awaitingChallenge");
    expect(applyCommand(state, p2, { kind: "challenge" }).ok).toBe(false);
    state = apply(state, p3, { kind: "challenge" });
    expect(state.phase.kind).toBe("awaitingProof");
    expect(applyCommand(state, p2, { kind: "pass" }).ok).toBe(false);
  });

  it("skips eliminated players and ends when one player remains", () => {
    let state = game([p1, p2], THREE_PLAYER_DECK);
    state = {
      ...state,
      players: state.players.map((player) =>
        player.id === p1 ? { ...player, coins: 7 } : player,
      ),
    };
    state = apply(state, p1, { kind: "coup", targetId: p2 });
    state = loseIfNeeded(state);
    state = apply(state, p2, { kind: "income" });
    state = {
      ...state,
      players: state.players.map((player) =>
        player.id === p1 ? { ...player, coins: 7 } : player,
      ),
      phase: { kind: "awaitingAction", actorId: p1 },
      actorId: p1,
    };
    state = apply(state, p1, { kind: "coup", targetId: p2 });
    state = loseIfNeeded(state);
    expect(state.phase).toEqual({ kind: "gameOver", winnerId: p1 });
  });
});

describe("hidden information", () => {
  it("never shows another player's face-down cards or court order", () => {
    const state = game([p1, p2, p3], THREE_PLAYER_DECK);
    const view = viewFor(state, p1);
    const serialized = JSON.stringify(view);
    expect(view.courtCount).toBe(9);
    expect(serialized.includes("court\":[")).toBe(false);
    for (const player of view.players) {
      if (player.id === p1) {
        continue;
      }
      expect(player.cards.every((item) => item.visibility === "hidden")).toBe(true);
    }
    expect(view.self.hand.map((item) => item.character)).toEqual(["duke", "contessa"]);
    const other = viewFor(state, p2);
    expect(other.self.hand.map((item) => item.character)).toEqual(["captain", "ambassador"]);
    expect(JSON.stringify(other.players.find((player) => player.id === p1)?.cards)).not.toContain("duke");
  });
});
