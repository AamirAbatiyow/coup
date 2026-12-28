import assert from "node:assert/strict";
import { apply } from "../src/apply.js";
import { createGameFromSetup } from "../src/createGame.js";
import { assertInvariants } from "../src/invariants.js";
import { createRng } from "../src/rng.js";
import {
  isPlayerId,
  type Command,
  type GameSetup,
  type GameState,
  type PlayerId,
  type Role,
} from "../src/types.js";

export const rng = createRng(1);

export function pid(value: string): PlayerId {
  if (!isPlayerId(value)) {
    throw new Error("bad id");
  }
  return value;
}

export function setupGame(setup: GameSetup): GameState {
  const state = createGameFromSetup(setup);
  assertInvariants(state);
  return state;
}

export function mustApply(
  state: GameState,
  player: string,
  command: Command,
): GameState {
  const result = apply(state, pid(player), command, rng);
  if (!result.ok) {
    assert.fail(`${player} ${command.kind} failed: ${result.error.code} ${result.error.message}`);
  }
  assertInvariants(result.state);
  return result.state;
}

export function mustReject(
  state: GameState,
  player: string,
  command: Command,
  code: string,
): void {
  const result = apply(state, pid(player), command, rng);
  assert.equal(result.ok, false);
  if (result.ok) {
    return;
  }
  assert.equal(result.error.code, code);
}

export function passChallenges(state: GameState): GameState {
  let next = state;
  while (
    next.phase.kind === "awaitActionChallenge" ||
    next.phase.kind === "awaitBlockChallenge"
  ) {
    const pending = next.phase.pending[0];
    if (pending === undefined) {
      break;
    }
    next = mustApply(next, pending, { kind: "pass" });
  }
  return next;
}

export function passBlocks(state: GameState): GameState {
  let next = state;
  while (next.phase.kind === "awaitBlock") {
    const pending = next.phase.pending[0];
    if (pending === undefined) {
      break;
    }
    next = mustApply(next, pending, { kind: "pass" });
  }
  return next;
}

export function passAll(state: GameState): GameState {
  return passBlocks(passChallenges(state));
}

export function revealIfPending(state: GameState, playerId: string): GameState {
  if (state.phase.kind !== "awaitLoseInfluence") {
    return state;
  }
  if (state.phase.player !== playerId) {
    throw new Error(`expected ${playerId} to lose influence`);
  }
  return mustApply(state, playerId, { kind: "reveal", influenceIndex: 0 });
}

export function player(state: GameState, id: string) {
  const found = state.players.find((entry) => entry.id === id);
  if (found === undefined) {
    throw new Error(`missing ${id}`);
  }
  return found;
}

export function threePlayerBase(overrides?: {
  a?: { coins?: number; influences?: Role[]; revealed?: Role[] };
  b?: { coins?: number; influences?: Role[]; revealed?: Role[] };
  c?: { coins?: number; influences?: Role[]; revealed?: Role[] };
  actor?: string;
}): GameSetup {
  const aInf = overrides?.a?.influences ?? ["duke", "assassin"];
  const bInf = overrides?.b?.influences ?? ["captain", "contessa"];
  const cInf = overrides?.c?.influences ?? ["ambassador", "duke"];
  const aRev = overrides?.a?.revealed ?? [];
  const bRev = overrides?.b?.revealed ?? [];
  const cRev = overrides?.c?.revealed ?? [];
  const used: Role[] = [...aInf, ...bInf, ...cInf, ...aRev, ...bRev, ...cRev];
  const pool: Role[] = [
    "duke",
    "duke",
    "duke",
    "assassin",
    "assassin",
    "assassin",
    "captain",
    "captain",
    "captain",
    "ambassador",
    "ambassador",
    "ambassador",
    "contessa",
    "contessa",
    "contessa",
  ];
  for (const role of used) {
    const index = pool.indexOf(role);
    if (index < 0) {
      throw new Error(`role ${role} overused in test setup`);
    }
    pool.splice(index, 1);
  }
  const coinsA = overrides?.a?.coins ?? 2;
  const coinsB = overrides?.b?.coins ?? 2;
  const coinsC = overrides?.c?.coins ?? 2;
  return {
    actor: overrides?.actor ?? "A",
    treasury: 50 - coinsA - coinsB - coinsC,
    deck: pool,
    players: [
      { id: "A", coins: coinsA, influences: aInf, revealed: aRev },
      { id: "B", coins: coinsB, influences: bInf, revealed: bRev },
      { id: "C", coins: coinsC, influences: cInf, revealed: cRev },
    ],
  };
}
