import { beforeEach, describe, expect, it } from "vitest";
import { applyCommand, replayCommands } from "../src/domain/engine.js";
import { checkInvariants } from "../src/domain/invariants.js";
import { projectView, viewContainsHiddenLeak } from "../src/domain/view.js";
import { nextRng } from "../src/domain/rng.js";
import type { Command } from "../src/domain/commands.js";
import type { ActiveState, GameState } from "../src/domain/types.js";
import {
  asActive,
  cid,
  hiddenCharacters,
  lobby,
  resetIds,
} from "./helpers.js";

function pick<T>(items: readonly T[], rng: { state: number }): T {
  const step = nextRng(rng.state);
  rng.state = step.state;
  return items[Math.floor(step.value * items.length)]!;
}

function randomCommand(state: ActiveState, rng: { state: number }): Command {
  const phase = state.phase;
  switch (phase.type) {
    case "awaiting_action": {
      const actor = state.players.find((player) => player.id === phase.actorId)!;
      const view = projectView(state, actor.id);
      const kind = pick(view.legal.actions, rng);
      if (kind === "coup" || kind === "assassinate" || kind === "steal") {
        return {
          type: "declare_action",
          commandId: cid(),
          actorId: actor.id,
          action: { kind, targetId: pick(view.legal.targets, rng) },
        };
      }
      return {
        type: "declare_action",
        commandId: cid(),
        actorId: actor.id,
        action: { kind },
      };
    }
    case "challenge_window": {
      const actorId = pick(phase.pendingPlayerIds, rng);
      const step = nextRng(rng.state);
      rng.state = step.state;
      if (step.value < 0.25) {
        return { type: "challenge", commandId: cid(), actorId };
      }
      return { type: "pass", commandId: cid(), actorId };
    }
    case "block_window": {
      const actorId = pick(phase.pendingPlayerIds, rng);
      const step = nextRng(rng.state);
      rng.state = step.state;
      if (
        step.value < 0.35 &&
        phase.eligibleBlockerIds.includes(actorId) &&
        phase.allowedBlocks.length > 0
      ) {
        return {
          type: "block",
          commandId: cid(),
          actorId,
          blockKind: pick(phase.allowedBlocks, rng),
        };
      }
      return { type: "pass", commandId: cid(), actorId };
    }
    case "awaiting_influence_loss": {
      const actor = state.players.find((player) => player.id === phase.playerId)!;
      const hidden = actor.influences.filter((influence) => !influence.revealed);
      return {
        type: "reveal_influence",
        commandId: cid(),
        actorId: actor.id,
        cardId: pick(hidden, rng).card.id,
      };
    }
    case "awaiting_exchange": {
      const actor = state.players.find((player) => player.id === phase.playerId)!;
      const hidden = actor.influences
        .filter((influence) => !influence.revealed)
        .map((influence) => influence.card.id);
      const pool = [...hidden, ...phase.drawn.map((card) => card.id)];
      return {
        type: "complete_exchange",
        commandId: cid(),
        actorId: actor.id,
        returnCardIds: pool.slice(-2),
      };
    }
    case "game_over":
      throw new Error("No command in game_over");
  }
}

function playRandomGame(playerCount: number, seed: number): {
  state: GameState;
  commands: Command[];
} {
  let state: GameState = lobby(
    Array.from({ length: playerCount }, (_, index) => `P${index + 1}`),
  );
  const start: Command = {
    type: "start_game",
    commandId: cid(),
    actorId: "p0",
    seed,
  };
  const started = applyCommand(state, start);
  if (!started.ok) {
    throw new Error(started.rejection.message);
  }
  state = started.state;
  const commands: Command[] = [start];
  const rng = { state: seed ^ 0x9e3779b9 };
  let steps = 0;
  while (state.status === "playing") {
    steps += 1;
    if (steps > 800) {
      throw new Error(`Game ${seed} did not finish`);
    }
    const command = randomCommand(asActive(state), rng);
    const result = applyCommand(state, command);
    if (!result.ok) {
      throw new Error(
        `${command.type} failed: ${result.rejection.code} ${result.rejection.message}`,
      );
    }
    state = result.state;
    commands.push(command);
    const errors = checkInvariants(state);
    if (errors.length > 0) {
      throw new Error(errors.join("; "));
    }
    for (const player of state.status === "lobby" ? [] : state.players) {
      const leak = viewContainsHiddenLeak(projectView(state, player.id), state, player.id);
      if (leak) {
        throw new Error(leak);
      }
    }
  }
  return { state, commands };
}

describe("simulation", () => {
  beforeEach(() => resetIds());

  it("plays random 2-6 player games to completion without invariant or leak failures", () => {
    for (const count of [2, 3, 4, 5, 6]) {
      for (let seed = 1; seed <= 8; seed += 1) {
        const { state } = playRandomGame(count, seed * 17 + count);
        expect(state.status).toBe("finished");
        if (state.status !== "lobby") {
          const living = state.players.filter(
            (player) => hiddenCharacters(state, player.id).length > 0,
          );
          expect(living).toHaveLength(1);
        }
      }
    }
  });

  it("replays command history to the same final state", () => {
    const { state, commands } = playRandomGame(4, 99);
    const replayed = replayCommands(
      lobby(["P1", "P2", "P3", "P4"]),
      commands,
    );
    expect(replayed.state.status).toBe(state.status);
    if (state.status !== "lobby" && replayed.state.status !== "lobby") {
      expect(replayed.state.phase).toEqual(state.phase);
      expect(replayed.state.players.map((player) => player.coins)).toEqual(
        state.players.map((player) => player.coins),
      );
    }
  });
});
