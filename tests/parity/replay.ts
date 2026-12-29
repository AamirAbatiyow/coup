import {
  assertInvariants,
  createGame,
  createGameFromSetup,
  createRng,
  type GameState,
} from "@coup/engine";
import { canonicalize, projectionLeaks, stableStringify } from "./canonical.ts";
import {
  applyTraceStep,
  tsDigest,
  type CorpusTrace,
  type GoldenCorpus,
} from "./corpus.ts";

function startState(trace: CorpusTrace): GameState {
  if (trace.start.kind === "setup") {
    return createGameFromSetup(trace.start.setup);
  }
  return createGame({
    playerIds: trace.start.playerIds,
    rng: createRng(trace.start.seed),
    ...(trace.start.startingPlayerId ? { startingPlayerId: trace.start.startingPlayerId } : {}),
  });
}

export function replayTrace(trace: CorpusTrace): void {
  let state = startState(trace);
  if (tsDigest(state) !== trace.initialTsDigest) {
    throw new Error(`${trace.id}: initial TS state mismatch`);
  }
  if (stableStringify(canonicalize(state)) !== stableStringify(trace.initialCanonical)) {
    throw new Error(`${trace.id}: initial canonical mismatch`);
  }
  const rng = createRng(trace.rngSeed);
  for (const [index, step] of trace.steps.entries()) {
    state = applyTraceStep(state, step, rng);
    assertInvariants(state);
    if (stableStringify(canonicalize(state)) !== stableStringify(step.canonical)) {
      throw new Error(`${trace.id} step ${index}: canonical state mismatch`);
    }
    if (tsDigest(state) !== step.tsDigest) {
      throw new Error(`${trace.id} step ${index}: bit-exact TS state mismatch`);
    }
    const leaks = projectionLeaks(state);
    if (leaks.length > 0) {
      throw new Error(`${trace.id} step ${index}: hidden card leak ${leaks.join(",")}`);
    }
    if (step.canonical.cardCount !== 15) {
      throw new Error(`${trace.id} step ${index}: card count ${step.canonical.cardCount}`);
    }
  }
}

export function replayCorpus(corpus: GoldenCorpus): { traces: number; steps: number } {
  if (corpus.format !== "coup-parity-v1") {
    throw new Error(`unsupported corpus format ${corpus.format}`);
  }
  let steps = 0;
  for (const trace of corpus.traces) {
    replayTrace(trace);
    steps += trace.steps.length;
  }
  return { traces: corpus.traces.length, steps };
}
