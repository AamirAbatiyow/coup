import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import {
  apply,
  applyCommand,
  createGame,
  createRng,
  encodeReducer,
  legalMoves,
  replayFromSeed,
  seed,
  type Command,
  type Envelope,
  type GameState,
  type ReducerState,
} from "../../../packages/coup-engine/src/index.ts";

const ROOT = dirname(fileURLToPath(import.meta.url));
const OUT = join(ROOT, "out");

function commandId(n: number): string {
  return `cmd-${String(n).padStart(4, "0")}`;
}

function pickMove(state: GameState, rng: { next(): number }) {
  const moves = legalMoves(state);
  if (moves.length === 0) {
    throw new Error(`no legal moves in ${state.phase.kind}`);
  }
  const index = Math.floor(rng.next() * moves.length);
  const move = moves[index];
  if (move === undefined) {
    throw new Error("missing move");
  }
  return move;
}

function illegalCommand(state: GameState): { playerId: string; command: Command } {
  const actor = state.actor;
  const other = state.players.find((player) => player.id !== actor)?.id ?? actor;
  return { playerId: other, command: { kind: "income" } };
}

function emitGame(seedValue: number, playerCount: number, steps: number): string[] {
  const playerIds = Array.from({ length: playerCount }, (_, i) => `P${i + 1}`);
  const cfg = { seed: seedValue, playerIds, startingPlayerId: playerIds[0] };
  let live = seed(cfg);
  const lines: string[] = [
    JSON.stringify({
      kind: "seed",
      seed: seedValue,
      playerIds,
      expect: encodeReducer(live),
    }),
  ];

  const chooser = createRng(seedValue ^ 0x9e3779b9);
  let n = 1;
  let applied = 0;
  while (live.game.phase.kind !== "gameOver" && applied < steps) {
    if (applied % 7 === 3) {
      const bad = illegalCommand(live.game);
      const envelope: Envelope = {
        commandId: commandId(n),
        playerId: bad.playerId,
        command: bad.command,
      };
      n += 1;
      const before = encodeReducer(live);
      const rejected = applyCommand(live, envelope);
      if (rejected.outcome.kind !== "rejected") {
        throw new Error(`expected rejection, got ${rejected.outcome.kind}`);
      }
      if (encodeReducer(rejected.state) !== before) {
        throw new Error("rejected command mutated reducer state");
      }
      if (rejected.state.seen.includes(envelope.commandId)) {
        throw new Error("rejected command consumed commandId");
      }
      live = rejected.state;
      lines.push(
        JSON.stringify({
          kind: "step",
          commandId: envelope.commandId,
          playerId: envelope.playerId,
          command: envelope.command,
          outcome: "rejected",
          expect: encodeReducer(live),
        }),
      );
    }

    const move = pickMove(live.game, chooser);
    const envelope: Envelope = {
      commandId: commandId(n),
      playerId: move.playerId,
      command: move.command,
    };
    n += 1;
    const accepted = applyCommand(live, envelope);
    if (accepted.outcome.kind !== "accepted") {
      throw new Error(
        `legal move rejected: ${move.playerId} ${JSON.stringify(move.command)} ${accepted.outcome.kind}`,
      );
    }
    live = accepted.state;
    applied += 1;
    lines.push(
      JSON.stringify({
        kind: "step",
        commandId: envelope.commandId,
        playerId: envelope.playerId,
        command: envelope.command,
        outcome: "accepted",
        expect: encodeReducer(live),
      }),
    );

    const duplicate = applyCommand(live, envelope);
    if (duplicate.outcome.kind !== "duplicate") {
      throw new Error("duplicate commandId was not ignored");
    }
    if (encodeReducer(duplicate.state) !== encodeReducer(live)) {
      throw new Error("duplicate command mutated reducer state");
    }
    live = duplicate.state;
    lines.push(
      JSON.stringify({
        kind: "step",
        commandId: envelope.commandId,
        playerId: envelope.playerId,
        command: envelope.command,
        outcome: "duplicate",
        expect: encodeReducer(live),
      }),
    );
  }

  const replayed = replayFromSeed(cfg, live.log);
  if (encodeReducer(replayed) !== encodeReducer(live)) {
    throw new Error(`replay mismatch for seed ${seedValue}`);
  }
  lines.push(JSON.stringify({ kind: "replay" }));
  return lines;
}

function checkEngineDeterminism(): void {
  const playerIds = ["P1", "P2", "P3"];
  const rngA = createRng(42);
  const rngB = createRng(42);
  const a = createGame({ playerIds, rng: rngA, startingPlayerId: "P1" });
  const b = createGame({ playerIds, rng: rngB, startingPlayerId: "P1" });
  if (JSON.stringify(a) !== JSON.stringify(b)) {
    throw new Error("createGame is not deterministic for a fixed seed");
  }
  const move = legalMoves(a)[0];
  if (move === undefined) {
    throw new Error("missing opening move");
  }
  const left = apply(a, move.playerId, move.command, rngA);
  const right = apply(b, move.playerId, move.command, rngB);
  if (JSON.stringify(left) !== JSON.stringify(right)) {
    throw new Error("apply is not deterministic for a fixed seed");
  }
}

function main(): void {
  mkdirSync(OUT, { recursive: true });
  checkEngineDeterminism();
  const lines: string[] = [];
  const seeds = [1, 7, 42, 99, 12345, 1000003];
  for (const [index, seedValue] of seeds.entries()) {
    const playerCount = 2 + (index % 5);
    lines.push(...emitGame(seedValue, playerCount, 80));
  }
  const path = join(OUT, "trace.jsonl");
  writeFileSync(path, `${lines.join("\n")}\n`);
  console.log(`wrote ${lines.length} records to ${path}`);
}

main();
