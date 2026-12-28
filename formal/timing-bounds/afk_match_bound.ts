import {
  apply,
  createGame,
  createRng,
  legalMovesForPlayer,
} from "@coup/engine";
import { timeoutCommand } from "../../src/bot.ts";
import { MAX_AFK_MATCH_WINDOWS } from "../../src/server/limits.ts";

function movers(state: ReturnType<typeof createGame>): string[] {
  return state.players
    .map((player) => player.id)
    .filter((id) => legalMovesForPlayer(state, id).length > 0);
}

function playAfk(playerCount: number, seed: number): {
  windows: number;
  over: boolean;
  turn: number;
} {
  const ids = Array.from({ length: playerCount }, (_, index) => `p${index}`);
  const rng = createRng(seed);
  let state = createGame({ playerIds: ids, rng });
  let windows = 0;
  while (state.phase.kind !== "gameOver" && windows < MAX_AFK_MATCH_WINDOWS + 5) {
    windows += 1;
    for (const playerId of movers(state)) {
      if (state.phase.kind === "gameOver") {
        break;
      }
      const command = timeoutCommand(state, playerId);
      if (!command) {
        continue;
      }
      const result = apply(state, playerId, command, rng);
      if (result.ok) {
        state = result.state;
      }
    }
  }
  return {
    windows,
    over: state.phase.kind === "gameOver",
    turn: state.turn,
  };
}

let maxWindows = 0;
for (const playerCount of [2, 3, 4, 5, 6]) {
  for (let seed = 1; seed <= 40; seed += 1) {
    const result = playAfk(playerCount, seed);
    if (!result.over) {
      throw new Error(
        `AFK ${playerCount}p seed ${seed} did not terminate: ${JSON.stringify(result)}`,
      );
    }
    if (result.windows > maxWindows) {
      maxWindows = result.windows;
    }
  }
}

if (maxWindows > MAX_AFK_MATCH_WINDOWS) {
  throw new Error(
    `AFK max windows ${maxWindows} exceeds MAX_AFK_MATCH_WINDOWS ${MAX_AFK_MATCH_WINDOWS}`,
  );
}

console.log(
  JSON.stringify({
    maxWindows,
    bound: MAX_AFK_MATCH_WINDOWS,
    seedsPerCount: 40,
  }),
);
