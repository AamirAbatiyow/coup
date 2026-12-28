import { pathToFileURL } from "node:url";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
export const REPO_ROOT = resolve(HERE, "../..");
export const DEFAULT_ENGINE_SRC = join(REPO_ROOT, "packages/coup-engine/src");

export type SutCard = { readonly id: string; readonly role: string };
export type SutPlayer = {
  readonly id: string;
  readonly coins: number;
  readonly influences: readonly SutCard[];
  readonly revealed: readonly SutCard[];
};
export type SutState = {
  readonly players: readonly SutPlayer[];
  readonly deck: readonly SutCard[];
  readonly treasury: number;
  readonly bank: number;
  readonly phase: { readonly kind: string; readonly [key: string]: unknown };
  readonly actor: string;
  readonly turn: number;
};
export type SutCommand = { readonly kind: string; readonly [key: string]: unknown };
export type SutApplyResult =
  | { readonly ok: true; readonly state: SutState }
  | { readonly ok: false; readonly error: { readonly code: string; readonly message: string } };
export type SutRng = { next(): number };
export type SutLegalMove = { readonly playerId: string; readonly command: SutCommand };

export type EngineSut = {
  readonly srcDir: string;
  apply(
    state: SutState,
    playerId: string,
    command: SutCommand,
    rng: SutRng,
  ): SutApplyResult;
  createGame(input: {
    readonly playerIds: readonly string[];
    readonly rng: SutRng;
    readonly startingPlayerId?: string;
    readonly bank?: number;
  }): SutState;
  createGameFromSetup(setup: unknown): SutState;
  createRng(seed: number): SutRng;
  projectStateForPlayer(state: SutState, playerId: string): unknown;
  hiddenCardIdsForViewer(state: SutState, viewer: string): string[];
  legalMoves(state: SutState): SutLegalMove[];
  checkInvariants(state: SutState): { code: string; message: string } | undefined;
};

async function importTs(srcDir: string, file: string): Promise<Record<string, unknown>> {
  const href = pathToFileURL(join(srcDir, file)).href;
  return (await import(href)) as Record<string, unknown>;
}

export async function loadEngineSut(
  srcDir = process.env.COUP_ENGINE_SRC ?? DEFAULT_ENGINE_SRC,
): Promise<EngineSut> {
  const resolved = resolve(srcDir);
  const applyMod = await importTs(resolved, "apply.ts");
  const createMod = await importTs(resolved, "createGame.ts");
  const rngMod = await importTs(resolved, "rng.ts");
  const projectMod = await importTs(resolved, "project.ts");
  const legalMod = await importTs(resolved, "legalMoves.ts");
  const invariantsMod = await importTs(resolved, "invariants.ts");

  const apply = applyMod.apply;
  const createGame = createMod.createGame;
  const createGameFromSetup = createMod.createGameFromSetup;
  const createRng = rngMod.createRng;
  const projectStateForPlayer = projectMod.projectStateForPlayer;
  const hiddenCardIdsForViewer = projectMod.hiddenCardIdsForViewer;
  const legalMoves = legalMod.legalMoves;
  const checkInvariants = invariantsMod.checkInvariants;

  if (
    typeof apply !== "function" ||
    typeof createGame !== "function" ||
    typeof createGameFromSetup !== "function" ||
    typeof createRng !== "function" ||
    typeof projectStateForPlayer !== "function" ||
    typeof hiddenCardIdsForViewer !== "function" ||
    typeof legalMoves !== "function" ||
    typeof checkInvariants !== "function"
  ) {
    throw new Error(`engine SUT at ${resolved} is missing required exports`);
  }

  return {
    srcDir: resolved,
    apply: apply as EngineSut["apply"],
    createGame: createGame as EngineSut["createGame"],
    createGameFromSetup: createGameFromSetup as EngineSut["createGameFromSetup"],
    createRng: createRng as EngineSut["createRng"],
    projectStateForPlayer: projectStateForPlayer as EngineSut["projectStateForPlayer"],
    hiddenCardIdsForViewer: hiddenCardIdsForViewer as EngineSut["hiddenCardIdsForViewer"],
    legalMoves: legalMoves as EngineSut["legalMoves"],
    checkInvariants: checkInvariants as EngineSut["checkInvariants"],
  };
}
