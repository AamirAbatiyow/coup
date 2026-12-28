import { readFileSync } from "node:fs";
import { apply } from "../../packages/coup-engine/src/apply.ts";
import { checkInvariants } from "../../packages/coup-engine/src/invariants.ts";
import { legalMovesForPlayer } from "../../packages/coup-engine/src/legalMoves.ts";
import { createRng } from "../../packages/coup-engine/src/rng.ts";
import {
  isCardId,
  isPlayerId,
  isRole,
  type Card,
  type Command,
  type GameState,
  type Phase,
  type PlayerId,
  type PlayerState,
  type Role,
} from "../../packages/coup-engine/src/types.ts";

type JsonCard = string;
type JsonPlayer = {
  id: string;
  coins: number;
  influences: JsonCard[];
  revealed: JsonCard[];
};
type JsonState = {
  players: JsonPlayer[];
  deck: JsonCard[];
  drawn?: JsonCard[];
  treasury: number;
  bank: number;
  phase: Record<string, unknown>;
  actor: string;
  turn: number;
};
type Expect = {
  ok: boolean;
  code?: string;
  actorCoinsDelta?: number;
  treasuryDelta?: number;
};
type Step = { playerId: string; command: Record<string, unknown>; expect: Expect };
type Case = {
  id: string;
  kind: string;
  state: JsonState;
  playerId?: string;
  command?: Record<string, unknown>;
  expect?: Expect;
  expectKinds?: string[];
  expectCoins?: number[] | Record<string, number>;
  expectTreasury?: number;
  steps?: Step[];
};

const rng = createRng(1);
let nextCard = 0;

function pid(value: string): PlayerId {
  if (!isPlayerId(value)) {
    throw new Error(`bad player id ${value}`);
  }
  return value;
}

function card(role: string): Card {
  if (!isRole(role)) {
    throw new Error(`bad role ${role}`);
  }
  const id = `card-${nextCard}`;
  nextCard += 1;
  if (!isCardId(id)) {
    throw new Error("bad card id");
  }
  return { id, role };
}

function cards(roles: readonly string[]): Card[] {
  return roles.map((role) => card(role));
}

function asRole(value: unknown): Role {
  if (typeof value !== "string" || !isRole(value)) {
    throw new Error(`bad role ${String(value)}`);
  }
  return value;
}

function buildPhase(raw: Record<string, unknown>, drawn: Card[]): Phase {
  const kind = raw.kind;
  if (kind === "awaitAction") {
    return { kind, actor: pid(String(raw.actor)) };
  }
  if (kind === "gameOver") {
    return { kind, winner: pid(String(raw.winner)) };
  }
  if (kind === "awaitExchange") {
    return { kind, actor: pid(String(raw.actor)), drawn };
  }
  throw new Error(`unsupported synthesized phase ${String(kind)}`);
}

function buildState(raw: JsonState): GameState {
  nextCard = 0;
  const drawn = cards(raw.drawn ?? []);
  const players: PlayerState[] = raw.players.map((player) => ({
    id: pid(player.id),
    coins: player.coins,
    influences: cards(player.influences),
    revealed: cards(player.revealed),
  }));
  return {
    players,
    deck: cards(raw.deck),
    treasury: raw.treasury,
    bank: raw.bank,
    phase: buildPhase(raw.phase, drawn),
    actor: pid(raw.actor),
    turn: raw.turn,
  };
}

function asCommand(raw: Record<string, unknown>): Command {
  const kind = raw.kind;
  if (kind === "coup" || kind === "assassinate" || kind === "steal") {
    return { kind, target: pid(String(raw.target)) };
  }
  if (kind === "block") {
    return { kind, role: asRole(raw.role) };
  }
  if (kind === "prove" || kind === "reveal") {
    return { kind, influenceIndex: Number(raw.influenceIndex ?? 0) };
  }
  if (
    kind === "income" ||
    kind === "foreignAid" ||
    kind === "tax" ||
    kind === "exchange" ||
    kind === "challenge" ||
    kind === "pass" ||
    kind === "concede"
  ) {
    return { kind };
  }
  throw new Error(`unsupported command ${String(kind)}`);
}

function playerCoins(state: GameState, id: string): number {
  const player = state.players.find((entry) => entry.id === id);
  if (player === undefined) {
    throw new Error(`missing ${id}`);
  }
  return player.coins;
}

function checkExpect(before: GameState, playerId: string, result: ReturnType<typeof apply>, expect: Expect, caseId: string): GameState {
  if (expect.ok) {
    if (!result.ok) {
      throw new Error(`${caseId}: expected ok, got ${result.error.code} ${result.error.message}`);
    }
    const failure = checkInvariants(result.state);
    if (failure !== undefined) {
      throw new Error(`${caseId}: invariant ${failure.code} ${failure.message}`);
    }
    if (expect.actorCoinsDelta !== undefined) {
      const delta = playerCoins(result.state, playerId) - playerCoins(before, playerId);
      if (delta !== expect.actorCoinsDelta) {
        throw new Error(`${caseId}: actor coin delta ${delta} != ${expect.actorCoinsDelta}`);
      }
    }
    if (expect.treasuryDelta !== undefined) {
      const delta = result.state.treasury - before.treasury;
      if (delta !== expect.treasuryDelta) {
        throw new Error(`${caseId}: treasury delta ${delta} != ${expect.treasuryDelta}`);
      }
    }
    return result.state;
  }
  if (result.ok) {
    throw new Error(`${caseId}: expected rejection ${expect.code}, command succeeded`);
  }
  if (expect.code !== undefined && result.error.code !== expect.code) {
    throw new Error(`${caseId}: expected ${expect.code}, got ${result.error.code}`);
  }
  return before;
}

function runCase(entry: Case): void {
  const state = buildState(entry.state);
  const setupFailure = checkInvariants(state);
  if (setupFailure !== undefined && state.phase.kind !== "gameOver") {
    // Dead players with a living actor are valid mid-game fixtures.
    if (!(setupFailure.code === "deadlock" || setupFailure.code === "winner")) {
      throw new Error(`${entry.id}: setup invariant ${setupFailure.code} ${setupFailure.message}`);
    }
  }

  if (entry.kind === "setupCoins") {
    const expected = entry.expectCoins;
    if (!Array.isArray(expected)) {
      throw new Error(`${entry.id}: missing coin vector`);
    }
    state.players.forEach((player, index) => {
      if (player.coins !== expected[index]) {
        throw new Error(`${entry.id}: ${player.id} coins ${player.coins} != ${expected[index]}`);
      }
    });
    if (entry.expectTreasury !== undefined && state.treasury !== entry.expectTreasury) {
      throw new Error(`${entry.id}: treasury ${state.treasury} != ${entry.expectTreasury}`);
    }
    return;
  }

  if (entry.kind === "legalKinds") {
    if (entry.playerId === undefined || entry.expectKinds === undefined) {
      throw new Error(`${entry.id}: legalKinds missing fields`);
    }
    const kinds = [...new Set(legalMovesForPlayer(state, pid(entry.playerId)).map((command) => command.kind))];
    const expected = [...entry.expectKinds].sort();
    const actual = [...kinds].sort();
    if (JSON.stringify(actual) !== JSON.stringify(expected)) {
      throw new Error(`${entry.id}: legal kinds ${actual.join(",")} != ${expected.join(",")}`);
    }
    return;
  }

  if (entry.kind === "apply") {
    if (entry.playerId === undefined || entry.command === undefined || entry.expect === undefined) {
      throw new Error(`${entry.id}: apply missing fields`);
    }
    const result = apply(state, pid(entry.playerId), asCommand(entry.command), rng);
    checkExpect(state, entry.playerId, result, entry.expect, entry.id);
    return;
  }

  if (entry.kind === "script") {
    if (entry.steps === undefined) {
      throw new Error(`${entry.id}: script missing steps`);
    }
    let current = state;
    for (const step of entry.steps) {
      const result = apply(current, pid(step.playerId), asCommand(step.command), rng);
      current = checkExpect(current, step.playerId, result, step.expect, entry.id);
    }
    if (entry.expectCoins !== undefined && !Array.isArray(entry.expectCoins)) {
      for (const [id, coins] of Object.entries(entry.expectCoins)) {
        if (playerCoins(current, id) !== coins) {
          throw new Error(`${entry.id}: ${id} coins ${playerCoins(current, id)} != ${coins}`);
        }
      }
    }
    return;
  }

  throw new Error(`${entry.id}: unknown case kind ${entry.kind}`);
}

function main(): void {
  const path = process.argv[2];
  if (path === undefined) {
    throw new Error("usage: check_engine.ts <witnesses.json>");
  }
  const payload = JSON.parse(readFileSync(path, "utf8")) as { cases: Case[] };
  let passed = 0;
  for (const entry of payload.cases) {
    runCase(entry);
    passed += 1;
  }
  process.stdout.write(JSON.stringify({ ok: true, passed, total: payload.cases.length }) + "\n");
}

main();
