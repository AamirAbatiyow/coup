import { existsSync } from "node:fs";
import { pathToFileURL } from "node:url";
import path from "node:path";

export type Engine = {
  apply: (
    state: GameState,
    playerId: string,
    command: Command,
    rng: { next(): number },
  ) => { ok: true; state: GameState } | { ok: false; error: { code: string; message: string } };
  createGameFromSetup: (setup: GameSetup) => GameState;
  createRng: (seed: number) => { next(): number };
  checkInvariants: (state: GameState) => { code: string; message: string } | undefined;
};

export type Role = "duke" | "assassin" | "captain" | "ambassador" | "contessa";

export type GameSetup = {
  actor: string;
  treasury: number;
  deck: Role[];
  players: Array<{
    id: string;
    coins: number;
    influences: Role[];
    revealed?: Role[];
  }>;
};

export type Command =
  | { kind: "assassinate"; target: string }
  | { kind: "challenge" }
  | { kind: "pass" }
  | { kind: "block"; role: Role }
  | { kind: "prove"; influenceIndex: number }
  | { kind: "concede" }
  | { kind: "reveal"; influenceIndex: number };

export type GameState = {
  players: Array<{
    id: string;
    coins: number;
    influences: Array<{ id: string; role: Role }>;
    revealed: Array<{ id: string; role: Role }>;
  }>;
  treasury: number;
  phase: { kind: string; player?: string; pending?: string[]; then?: { kind: string } };
  actor: string;
};

function moduleUrl(dir: string, base: string): string {
  const js = path.join(dir, `${base}.js`);
  const ts = path.join(dir, `${base}.ts`);
  return pathToFileURL(existsSync(js) ? js : ts).href;
}

export async function loadEngine(engineDir: string): Promise<Engine> {
  const apply = await import(moduleUrl(engineDir, "apply"));
  const create = await import(moduleUrl(engineDir, "createGame"));
  const rng = await import(moduleUrl(engineDir, "rng"));
  const invariants = await import(moduleUrl(engineDir, "invariants"));
  return {
    apply: apply.apply,
    createGameFromSetup: create.createGameFromSetup,
    createRng: rng.createRng,
    checkInvariants: invariants.checkInvariants,
  };
}

export function defaultEngineDist(): string {
  if (process.env.COUP_ENGINE_DIST) {
    return process.env.COUP_ENGINE_DIST;
  }
  return path.resolve(
    path.dirname(new URL(import.meta.url).pathname),
    "../../../packages/coup-engine/dist/src",
  );
}
