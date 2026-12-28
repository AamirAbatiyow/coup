import { beforeEach, describe, expect, it } from "vitest";
import { applyEvents, replay } from "../src/domain/apply.js";
import { applyCommand, createLobby } from "../src/domain/engine.js";
import {
  asActive,
  cid,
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

function passBlocksFully(state: ActiveState): ActiveState {
  return asActive(passBlocks(state));
}

function revealIfNeeded(state: ActiveState): ActiveState {
  let current = state;
  while (current.phase.type === "awaiting_influence_loss") {
    current = asActive(
      reveal(
        current,
        current.phase.playerId,
        firstHiddenId(current, current.phase.playerId),
      ),
    );
  }
  return current;
}

describe("edge cases", () => {
  beforeEach(() => resetIds());

  it("steal takes 0 coins when the target has none", () => {
    let state = startGame(["A", "B", "C"], 6);
    state = asActive(declare(state, "p0", { kind: "steal", targetId: "p1" }));
    state = asActive(passChallenges(state));
    state = passBlocksFully(state);
    expect(player(state, "p1").coins).toBe(0);
    state = asActive(declare(state, "p1", { kind: "exchange" }));
    state = asActive(passChallenges(state));
    if (state.phase.type !== "awaiting_exchange") {
      throw new Error("expected exchange");
    }
    const hidden = player(state, "p1")
      .influences.filter((influence) => !influence.revealed)
      .map((influence) => influence.card.id);
    const pool = [...hidden, ...state.phase.drawn.map((card) => card.id)];
    const exchanged = applyCommand(state, {
      type: "complete_exchange",
      commandId: cid(),
      actorId: "p1",
      returnCardIds: pool.slice(2),
    });
    if (!exchanged.ok) {
      throw new Error(exchanged.rejection.message);
    }
    state = asActive(exchanged.state);
    expect(player(state, "p1").coins).toBe(0);
    const before = player(state, "p2").coins;
    state = asActive(declare(state, "p2", { kind: "steal", targetId: "p1" }));
    state = asActive(passChallenges(state));
    state = passBlocksFully(state);
    expect(player(state, "p1").coins).toBe(0);
    expect(player(state, "p2").coins).toBe(before);
  });

  it("steals exactly 1 coin from a 1-coin target", () => {
    let state = startGame(["A", "B", "C"], 6);
    state = asActive(declare(state, "p0", { kind: "steal", targetId: "p1" }));
    state = asActive(passChallenges(state));
    state = passBlocksFully(state);
    expect(player(state, "p1").coins).toBe(0);
    state = asActive(declare(state, "p1", { kind: "income" }));
    expect(player(state, "p1").coins).toBe(1);
    state = asActive(declare(state, "p2", { kind: "income" }));
    const before = player(state, "p0").coins;
    state = asActive(declare(state, "p0", { kind: "steal", targetId: "p1" }));
    state = asActive(passChallenges(state));
    state = passBlocksFully(state);
    expect(player(state, "p1").coins).toBe(0);
    expect(player(state, "p0").coins).toBe(before + 1);
  });

  it("returns eliminated players' coins to the treasury", () => {
    let state = startGame(["A", "B"], 5);
    let guard = 0;
    while (state.status === "playing") {
      guard += 1;
      if (guard > 80) {
        throw new Error("elimination loop");
      }
      state = revealIfNeeded(state);
      if (state.status !== "playing") {
        break;
      }
      if (state.phase.type !== "awaiting_action") {
        throw new Error(state.phase.type);
      }
      const actor = state.phase.actorId;
      const target = actor === "p0" ? "p1" : "p0";
      if (player(state, actor).coins >= 7) {
        state = asActive(declare(state, actor, { kind: "coup", targetId: target }));
      } else {
        state = asActive(declare(state, actor, { kind: "income" }));
      }
    }
    expect(state.status).toBe("finished");
    const loser = state.players.find((seated) => hiddenCharacters(state, seated.id).length === 0);
    expect(loser).toBeTruthy();
    expect(loser?.coins).toBe(0);
  });

  it("first challenge wins and a second challenge is rejected", () => {
    let state = startGame(["A", "B", "C"], 21);
    state = asActive(declare(state, "p0", { kind: "tax" }));
    const first = applyCommand(state, {
      type: "challenge",
      commandId: cid(),
      actorId: "p1",
    });
    expect(first.ok).toBe(true);
    if (!first.ok) {
      return;
    }
    const second = applyCommand(first.state, {
      type: "challenge",
      commandId: cid(),
      actorId: "p2",
    });
    expect(second.ok).toBe(false);
  });

  it("replays domain events to the same state", () => {
    const lobbyState = createLobby("game-1");
    const join = applyCommand(lobbyState, {
      type: "join",
      commandId: cid(),
      playerId: "p0",
      name: "A",
    });
    expect(join.ok).toBe(true);
    if (!join.ok) {
      return;
    }
    expect(applyEvents(lobbyState, join.events)).toEqual(join.state);
    expect(replay(createLobby("game-1"), join.events)).toEqual(join.state);
  });

  it("allows rematch after a finished game", () => {
    let state = startGame(["A", "B"], 5);
    let guard = 0;
    while (state.status === "playing") {
      guard += 1;
      if (guard > 80) {
        throw new Error("rematch setup loop");
      }
      state = revealIfNeeded(state);
      if (state.status !== "playing") {
        break;
      }
      if (state.phase.type !== "awaiting_action") {
        throw new Error(state.phase.type);
      }
      const actor = state.phase.actorId;
      const target = actor === "p0" ? "p1" : "p0";
      if (player(state, actor).coins >= 7) {
        state = asActive(declare(state, actor, { kind: "coup", targetId: target }));
      } else {
        state = asActive(declare(state, actor, { kind: "income" }));
      }
    }
    const rematch = applyCommand(state, {
      type: "rematch",
      commandId: cid(),
      actorId: "p0",
      seed: 77,
    });
    expect(rematch.ok).toBe(true);
    if (!rematch.ok) {
      return;
    }
    const next = asActive(rematch.state);
    expect(next.status).toBe("playing");
    expect(next.turnNumber).toBe(1);
    expect(hiddenCharacters(next, "p0")).toHaveLength(2);
  });
});
