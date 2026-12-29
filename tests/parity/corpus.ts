import { createHash } from "node:crypto";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import {
  apply,
  assertInvariants,
  createGame,
  createGameFromSetup,
  createRng,
  isPlayerId,
  type Command,
  type GameState,
  type PlayerId,
} from "@coup/engine";
import { canonicalize, projectionLeaks, type CanonicalState } from "./canonical.ts";
import { asEngineCommand, SCENARIOS, type Scenario, type TraceCommand, type TraceStep } from "./scenarios.ts";

export const CORPUS_PATH = join(fileURLToPath(new URL(".", import.meta.url)), "golden-traces.json");

export type CorpusStep = {
  player: string;
  command: TraceCommand;
  resolvedCommand: Command;
  ok: boolean;
  errorCode?: string;
  rngSensitive: boolean;
  canonical: CanonicalState;
  tsDigest: string;
};

export type CorpusTrace = {
  id: string;
  title: string;
  rngSeed: number;
  replay: "both" | "ts";
  start: Scenario["start"];
  initialCanonical: CanonicalState;
  initialTsDigest: string;
  steps: CorpusStep[];
};

export type GoldenCorpus = {
  format: "coup-parity-v1";
  generatedBy: "typescript-engine";
  rules: string;
  traces: CorpusTrace[];
};

function pid(value: string): PlayerId {
  if (!isPlayerId(value)) {
    throw new Error(`bad player id ${value}`);
  }
  return value;
}

function startState(scenario: Scenario): GameState {
  if (scenario.start.kind === "setup") {
    return createGameFromSetup(scenario.start.setup);
  }
  return createGame({
    playerIds: scenario.start.playerIds,
    rng: createRng(scenario.start.seed),
    ...(scenario.start.startingPlayerId
      ? { startingPlayerId: scenario.start.startingPlayerId }
      : {}),
  });
}

export function resolveCommand(state: GameState, player: string, command: TraceCommand): Command {
  const engineCommand = asEngineCommand(command);
  if (engineCommand.kind !== "returnCards") {
    return engineCommand;
  }
  if (engineCommand.cardIds[0] !== "auto" && engineCommand.cardIds[1] !== "auto") {
    return engineCommand;
  }
  if (state.phase.kind !== "awaitExchange") {
    throw new Error("auto returnCards requires awaitExchange");
  }
  const drawn = state.phase.drawn;
  if (drawn.length !== 2 || drawn[0] === undefined || drawn[1] === undefined) {
    throw new Error("exchange draw is incomplete");
  }
  void player;
  return { kind: "returnCards", cardIds: [drawn[0].id, drawn[1].id] };
}

function rngSensitive(command: Command): boolean {
  return command.kind === "prove" || command.kind === "returnCards";
}

export function tsDigest(state: GameState): string {
  return createHash("sha256").update(JSON.stringify(state)).digest("hex");
}

export function playScenario(scenario: Scenario): CorpusTrace {
  let state = startState(scenario);
  assertInvariants(state);
  const leaks = projectionLeaks(state);
  if (leaks.length > 0) {
    throw new Error(`${scenario.id} initial leak ${leaks.join(",")}`);
  }
  const rng = createRng(scenario.rngSeed);
  const steps: CorpusStep[] = [];
  for (const step of scenario.steps) {
    const resolved = step.expectReject
      ? asEngineCommand(step.command)
      : resolveCommand(state, step.player, step.command);
    const result = apply(state, pid(step.player), resolved, rng);
    if (step.expectReject) {
      if (result.ok) {
        throw new Error(`${scenario.id}: expected ${step.expectReject} for ${step.player} ${step.command.kind}`);
      }
      if (result.error.code !== step.expectReject) {
        throw new Error(
          `${scenario.id}: expected ${step.expectReject}, got ${result.error.code} for ${step.command.kind}`,
        );
      }
      steps.push({
        player: step.player,
        command: step.command,
        resolvedCommand: resolved,
        ok: false,
        errorCode: result.error.code,
        rngSensitive: false,
        canonical: canonicalize(state),
        tsDigest: tsDigest(state),
      });
      continue;
    }
    if (!result.ok) {
      throw new Error(
        `${scenario.id}: ${step.player} ${resolved.kind} failed ${result.error.code} ${result.error.message}`,
      );
    }
    state = result.state;
    assertInvariants(state);
    const stepLeaks = projectionLeaks(state);
    if (stepLeaks.length > 0) {
      throw new Error(`${scenario.id} leak ${stepLeaks.join(",")}`);
    }
    steps.push({
      player: step.player,
      command: step.command,
      resolvedCommand: resolved,
      ok: true,
      rngSensitive: rngSensitive(resolved),
      canonical: canonicalize(state),
      tsDigest: tsDigest(state),
    });
  }
  const initial = startState(scenario);
  return {
    id: scenario.id,
    title: scenario.title,
    rngSeed: scenario.rngSeed,
    replay: scenario.replay,
    start: scenario.start,
    initialCanonical: canonicalize(initial),
    initialTsDigest: tsDigest(initial),
    steps,
  };
}

export function buildCorpus(): GoldenCorpus {
  return {
    format: "coup-parity-v1",
    generatedBy: "typescript-engine",
    rules: "docs/COUP_RULES_SPEC.md",
    traces: SCENARIOS.map(playScenario),
  };
}

export async function writeCorpus(corpus: GoldenCorpus = buildCorpus()): Promise<void> {
  await mkdir(dirname(CORPUS_PATH), { recursive: true });
  await writeFile(CORPUS_PATH, `${JSON.stringify(corpus, null, 2)}\n`, "utf8");
}

export async function readCorpus(): Promise<GoldenCorpus> {
  const raw = await readFile(CORPUS_PATH, "utf8");
  return JSON.parse(raw) as GoldenCorpus;
}

export function applyTraceStep(
  state: GameState,
  step: CorpusStep,
  rng: ReturnType<typeof createRng>,
): GameState {
  const result = apply(state, pid(step.player), step.resolvedCommand, rng);
  if (step.ok) {
    if (!result.ok) {
      throw new Error(`expected success, got ${result.error.code}`);
    }
    return result.state;
  }
  if (result.ok) {
    throw new Error(`expected rejection ${step.errorCode}`);
  }
  if (result.error.code !== step.errorCode) {
    throw new Error(`expected ${step.errorCode}, got ${result.error.code}`);
  }
  return state;
}

export type { TraceStep };
