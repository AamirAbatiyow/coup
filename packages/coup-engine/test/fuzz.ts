import { apply } from "../src/apply.js";
import { createGame } from "../src/createGame.js";
import { checkInvariants } from "../src/invariants.js";
import { legalMoves } from "../src/legalMoves.js";
import { hiddenCardIdsForViewer, projectStateForPlayer } from "../src/project.js";
import { createRng } from "../src/rng.js";
import type { Command, GameState, LegalMove, PlayerId, Rng } from "../src/types.js";

type Strategy =
  | "random"
  | "alwaysChallenge"
  | "alwaysBlock"
  | "aggressive"
  | "preferBluff"
  | "passive";

type FuzzStats = {
  games: number;
  transitions: number;
  wins: number;
  playerCounts: Record<number, number>;
  strategies: Record<Strategy, number>;
};

const STRATEGIES: readonly Strategy[] = [
  "random",
  "alwaysChallenge",
  "alwaysBlock",
  "aggressive",
  "preferBluff",
  "passive",
];

function parseArgs(argv: readonly string[]): { games: number; label: string } {
  let games = 100000;
  let label = "full";
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--games") {
      const value = argv[i + 1];
      if (value !== undefined) {
        games = Number(value);
      }
    }
    if (arg === "--label") {
      const value = argv[i + 1];
      if (value !== undefined) {
        label = value;
      }
    }
  }
  if (!Number.isInteger(games) || games <= 0) {
    throw new Error("games must be a positive integer");
  }
  return { games, label };
}

function commandScore(
  state: GameState,
  move: LegalMove,
  strategy: Strategy,
): number {
  const command = move.command;
  switch (strategy) {
    case "random":
      return 1;
    case "alwaysChallenge":
      if (command.kind === "challenge") return 100;
      if (command.kind === "prove") return 80;
      if (command.kind === "pass") return 1;
      return 10;
    case "alwaysBlock":
      if (command.kind === "block") return 100;
      if (command.kind === "pass" && state.phase.kind === "awaitBlock") return 1;
      return 10;
    case "aggressive":
      if (command.kind === "coup") return 90;
      if (command.kind === "assassinate") return 80;
      if (command.kind === "steal") return 70;
      if (command.kind === "challenge") return 60;
      if (command.kind === "income") return 5;
      return 20;
    case "preferBluff":
      if (
        command.kind === "tax" ||
        command.kind === "steal" ||
        command.kind === "assassinate" ||
        command.kind === "exchange" ||
        command.kind === "block"
      ) {
        return 80;
      }
      if (command.kind === "concede") return 5;
      return 15;
    case "passive":
      if (command.kind === "income") return 90;
      if (command.kind === "pass") return 80;
      if (command.kind === "coup") return 40;
      if (command.kind === "challenge" || command.kind === "block") return 2;
      return 10;
    default: {
      const exhaustive: never = strategy;
      throw new Error(`unknown strategy ${exhaustive}`);
    }
  }
}

function pickMove(state: GameState, moves: readonly LegalMove[], rng: Rng, strategy: Strategy): LegalMove {
  const weights = moves.map((move) => commandScore(state, move, strategy));
  const total = weights.reduce((sum, weight) => sum + weight, 0);
  let ticket = rng.next() * total;
  for (let i = 0; i < moves.length; i += 1) {
    const weight = weights[i];
    const move = moves[i];
    if (weight === undefined || move === undefined) {
      continue;
    }
    ticket -= weight;
    if (ticket <= 0) {
      return move;
    }
  }
  const fallback = moves[moves.length - 1];
  if (fallback === undefined) {
    throw new Error("no move to pick");
  }
  return fallback;
}

function assertHidden(state: GameState): void {
  for (const player of state.players) {
    const json = JSON.stringify(projectStateForPlayer(state, player.id));
    for (const hiddenId of hiddenCardIdsForViewer(state, player.id)) {
      if (json.includes(`"${hiddenId}"`)) {
        throw new Error(`hidden card ${hiddenId} leaked to ${player.id}`);
      }
    }
  }
}

function playGame(
  seed: number,
  playerCount: number,
  strategy: Strategy,
): { transitions: number; winner: PlayerId } {
  const rng = createRng(seed);
  const playerIds = Array.from({ length: playerCount }, (_, index) => `P${index + 1}`);
  const startingPlayerId = playerIds[0];
  if (startingPlayerId === undefined) {
    throw new Error("missing starting player");
  }
  let state = createGame({ playerIds, rng, startingPlayerId });
  const startFailure = checkInvariants(state);
  if (startFailure !== undefined) {
    throw new Error(`seed ${seed} start ${startFailure.code}: ${startFailure.message}`);
  }
  assertHidden(state);

  let transitions = 0;
  const maxTransitions = 4000;
  while (state.phase.kind !== "gameOver") {
    const moves = legalMoves(state);
    if (moves.length === 0) {
      throw new Error(`seed ${seed} deadlock in ${state.phase.kind}`);
    }
    const move = pickMove(state, moves, rng, strategy);
    const result = apply(state, move.playerId, move.command, rng);
    if (!result.ok) {
      throw new Error(
        `seed ${seed} legal move rejected: ${move.playerId} ${describe(move.command)} ${result.error.code}`,
      );
    }
    state = result.state;
    transitions += 1;
    const failure = checkInvariants(state);
    if (failure !== undefined) {
      throw new Error(
        `seed ${seed} step ${transitions} ${failure.code}: ${failure.message}`,
      );
    }
    assertHidden(state);
    if (transitions > maxTransitions) {
      throw new Error(`seed ${seed} exceeded ${maxTransitions} transitions`);
    }
  }
  assertHidden(state);
  const living = state.players.filter((player) => player.influences.length > 0);
  if (living.length !== 1 || living[0]?.id !== state.phase.winner) {
    throw new Error(`seed ${seed} ended without exactly one winner`);
  }
  return { transitions, winner: state.phase.winner };
}

function describe(command: Command): string {
  return JSON.stringify(command);
}

function main(): void {
  const { games, label } = parseArgs(process.argv.slice(2));
  const stats: FuzzStats = {
    games: 0,
    transitions: 0,
    wins: 0,
    playerCounts: { 2: 0, 3: 0, 4: 0, 5: 0, 6: 0 },
    strategies: {
      random: 0,
      alwaysChallenge: 0,
      alwaysBlock: 0,
      aggressive: 0,
      preferBluff: 0,
      passive: 0,
    },
  };
  const started = Date.now();
  for (let i = 0; i < games; i += 1) {
    const seed = 1000003 + i * 9973;
    const playerCount = 2 + (i % 5);
    const strategy = STRATEGIES[i % STRATEGIES.length];
    if (strategy === undefined) {
      throw new Error("missing strategy");
    }
    const result = playGame(seed, playerCount, strategy);
    stats.games += 1;
    stats.transitions += result.transitions;
    stats.wins += 1;
    stats.playerCounts[playerCount] = (stats.playerCounts[playerCount] ?? 0) + 1;
    stats.strategies[strategy] += 1;
    if ((i + 1) % 10000 === 0) {
      const elapsed = ((Date.now() - started) / 1000).toFixed(1);
      process.stdout.write(
        `progress ${label} ${i + 1}/${games} transitions=${stats.transitions} elapsed=${elapsed}s\n`,
      );
    }
  }
  const elapsedMs = Date.now() - started;
  process.stdout.write(
    JSON.stringify(
      {
        label,
        ok: true,
        games: stats.games,
        wins: stats.wins,
        transitions: stats.transitions,
        playerCounts: stats.playerCounts,
        strategies: stats.strategies,
        elapsedMs,
      },
      null,
      2,
    ) + "\n",
  );
}

main();
