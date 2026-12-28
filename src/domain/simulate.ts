import { applyCommand, createGame, replayGame } from "./engine.js";
import { chooseBotCommand } from "./bot.js";
import { actingPlayerIds } from "./legal.js";
import { assertInvariants } from "./invariants.js";
import type { GameState, PlayerSetup } from "./types.js";

export type SimulationResult = {
  seed: number;
  playerCount: number;
  steps: number;
  winnerId: string;
  replayMatched: boolean;
};

export function playBotGame(options: {
  seed: number;
  playerCount: number;
  maxSteps?: number;
}): { state: GameState; steps: number } {
  const playerCount = options.playerCount;
  const maxSteps = options.maxSteps ?? 4000;
  const players: PlayerSetup[] = Array.from({ length: playerCount }, (_, i) => ({
    id: `p${i}`,
    name: `Bot ${i + 1}`,
  }));
  let state = createGame({ seed: options.seed, players });
  assertInvariants(state);

  let steps = 0;
  while (state.phase.type !== "GameOver") {
    if (steps >= maxSteps) {
      throw new Error(
        `Deadlock or non-terminating game seed=${options.seed} players=${playerCount} phase=${state.phase.type}`,
      );
    }
    const actors = actingPlayerIds(state);
    if (actors.length === 0) {
      throw new Error(
        `No actor but game not over seed=${options.seed} phase=${state.phase.type}`,
      );
    }
    const actorId = actors[0]!;
    const command = chooseBotCommand(
      state,
      actorId,
      (options.seed + steps * 997 + actorId.charCodeAt(1)) >>> 0,
    );
    if (!command) {
      throw new Error(`Bot ${actorId} had no command in phase ${state.phase.type}`);
    }
    state = applyCommand(state, actorId, command);
    assertInvariants(state);
    steps += 1;
  }

  return { state, steps };
}

export function runSimulations(count: number, startSeed = 1): SimulationResult[] {
  const results: SimulationResult[] = [];
  for (let i = 0; i < count; i++) {
    const seed = startSeed + i;
    const playerCount = 2 + (i % 5);
    const players: PlayerSetup[] = Array.from({ length: playerCount }, (_, p) => ({
      id: `p${p}`,
      name: `Bot ${p + 1}`,
    }));
    const { state, steps } = playBotGame({ seed, playerCount });
    if (state.phase.type !== "GameOver") {
      throw new Error(`Game did not finish for seed ${seed}`);
    }
    const replayed = replayGame(seed, players, state.log);
    const replayMatched =
      replayed.phase.type === "GameOver" &&
      replayed.phase.winnerId === state.phase.winnerId &&
      replayed.log.length === state.log.length &&
      replayed.players.every(
        (p, idx) =>
          p.coins === state.players[idx]?.coins &&
          p.alive === state.players[idx]?.alive,
      );
    if (!replayMatched) {
      throw new Error(`Replay mismatch for seed ${seed}`);
    }
    results.push({
      seed,
      playerCount,
      steps,
      winnerId: state.phase.winnerId,
      replayMatched,
    });
  }
  return results;
}
