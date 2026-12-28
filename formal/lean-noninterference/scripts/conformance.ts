/**
 * Check that the real Coup projection matches the Lean model.
 *
 * Player seats: `projectStateForPlayer` from `@coup/engine`.
 * Spectators: public snapshot rules from `src/shared/snapshot.ts`
 * (no owned cards, every face-down influence hidden, exchange draws hidden).
 */
import { spawnSync } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import {
  apply,
  createGame,
  createGameFromSetup,
  createRng,
  legalMoves,
  projectStateForPlayer,
  type Card,
  type GameState,
  type PlayerId,
  type ProjectedState,
  type Role,
} from "../../../packages/coup-engine/dist/src/index.js";
import {
  buildSnapshot,
  findLeakedCardIds,
  hiddenIdsForViewer,
} from "../../../src/shared/snapshot.ts";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const CONFORMANCE_BIN = join(ROOT, ".lake", "build", "bin", "conformance");

type ViewerJson =
  | { kind: "player"; seat: string }
  | { kind: "spectator" };

type CaseJson = { state: GameState; viewer: ViewerJson };

function fail(message: string): never {
  throw new Error(message);
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function deepEqual(a: unknown, b: unknown): boolean {
  if (a === b) {
    return true;
  }
  if (Array.isArray(a) && Array.isArray(b)) {
    return a.length === b.length && a.every((item, i) => deepEqual(item, b[i]));
  }
  if (isRecord(a) && isRecord(b)) {
    const keysA = Object.keys(a).sort();
    const keysB = Object.keys(b).sort();
    if (keysA.length !== keysB.length || keysA.some((key, i) => key !== keysB[i])) {
      return false;
    }
    return keysA.every((key) => deepEqual(a[key], b[key]));
  }
  return false;
}

function spectatorProject(state: GameState): ProjectedState {
  return {
    players: state.players.map((player) => ({
      id: player.id,
      coins: player.coins,
      influenceCount: player.influences.length,
      influences: player.influences.map(() => ({ visibility: "hidden" as const })),
      revealed: player.revealed,
      eliminated: player.influences.length === 0,
    })),
    deckCount: state.deck.length,
    treasury: state.treasury,
    bank: state.bank,
    phase:
      state.phase.kind === "awaitExchange"
        ? {
            kind: "awaitExchange",
            actor: state.phase.actor,
            drawn: state.phase.drawn.map(() => ({ visibility: "hidden" as const })),
            drawnCount: state.phase.drawn.length,
          }
        : state.phase,
    actor: state.actor,
    turn: state.turn,
  };
}

function expectedView(state: GameState, viewer: ViewerJson): unknown {
  if (viewer.kind === "spectator") {
    return spectatorProject(state);
  }
  return projectStateForPlayer(state, viewer.seat as PlayerId);
}

function leanProject(cases: CaseJson[]): unknown[] {
  const result = spawnSync(CONFORMANCE_BIN, {
    input: JSON.stringify({ cases }),
    encoding: "utf8",
    maxBuffer: 32 * 1024 * 1024,
  });
  if (result.status !== 0) {
    fail(`Lean conformance failed: ${result.stderr || result.stdout}`);
  }
  const parsed: unknown = JSON.parse(result.stdout);
  if (!isRecord(parsed) || !Array.isArray(parsed.views)) {
    fail("Lean conformance returned a malformed payload");
  }
  return parsed.views;
}

function permute<T>(items: readonly T[], seed: number): T[] {
  const rng = createRng(seed);
  const next = items.slice();
  for (let i = next.length - 1; i > 0; i -= 1) {
    const j = Math.floor(rng.next() * (i + 1));
    const left = next[i];
    const right = next[j];
    if (left === undefined || right === undefined) {
      fail("permute index");
    }
    next[i] = right;
    next[j] = left;
  }
  return next;
}

function swapOpponentSecrets(state: GameState, viewer: string): GameState {
  const players = state.players.map((player) => {
    if (player.id === viewer) {
      return player;
    }
    return player;
  });
  const opponents = players.filter((player) => player.id !== viewer);
  if (opponents.length < 1) {
    return state;
  }
  const pool: Card[] = [
    ...opponents.flatMap((player) => player.influences),
    ...state.deck,
    ...(state.phase.kind === "awaitExchange" && state.phase.actor !== viewer
      ? state.phase.drawn
      : []),
  ];
  const rotated = pool.length === 0 ? pool : [...pool.slice(1), pool[0]!];
  let cursor = 0;
  const take = (n: number): Card[] => {
    const slice = rotated.slice(cursor, cursor + n);
    cursor += n;
    return slice;
  };
  const nextPlayers = state.players.map((player) => {
    if (player.id === viewer) {
      return player;
    }
    return { ...player, influences: take(player.influences.length) };
  });
  const nextDeck = take(state.deck.length);
  const nextPhase =
    state.phase.kind === "awaitExchange" && state.phase.actor !== viewer
      ? { ...state.phase, drawn: take(state.phase.drawn.length) }
      : state.phase;
  return { ...state, players: nextPlayers, deck: nextDeck, phase: nextPhase };
}

function threePlayerSetup() {
  return createGameFromSetup({
    actor: "A",
    treasury: 44,
    deck: [
      "assassin",
      "assassin",
      "captain",
      "captain",
      "ambassador",
      "ambassador",
      "contessa",
      "contessa",
      "duke",
    ],
    players: [
      { id: "A", coins: 2, influences: ["ambassador", "duke"] },
      { id: "B", coins: 2, influences: ["captain", "contessa"] },
      { id: "C", coins: 2, influences: ["duke", "assassin"] },
    ],
  });
}

function collectStates(): GameState[] {
  const states: GameState[] = [];
  for (const n of [2, 3, 4, 5, 6]) {
    const ids = Array.from({ length: n }, (_, i) => String.fromCharCode(65 + i));
    states.push(createGame({ playerIds: ids, rng: createRng(100 + n) }));
  }

  let exchange = threePlayerSetup();
  const afterExchange = apply(exchange, "A" as PlayerId, { kind: "exchange" }, createRng(1));
  if (!afterExchange.ok) {
    fail("exchange declare failed");
  }
  exchange = afterExchange.state;
  states.push(exchange);
  while (
    exchange.phase.kind === "awaitActionChallenge" ||
    exchange.phase.kind === "awaitBlockChallenge"
  ) {
    const pending = exchange.phase.pending[0];
    if (pending === undefined) {
      break;
    }
    const passed = apply(exchange, pending, { kind: "pass" }, createRng(2));
    if (!passed.ok) {
      fail(`pass failed: ${passed.error.code}`);
    }
    exchange = passed.state;
    states.push(exchange);
  }
  if (exchange.phase.kind !== "awaitExchange") {
    fail(`expected awaitExchange, got ${exchange.phase.kind}`);
  }

  let played = createGame({
    playerIds: ["A", "B", "C", "D"],
    rng: createRng(7),
  });
  states.push(played);
  for (let step = 0; step < 40; step += 1) {
    const moves = legalMoves(played);
    if (moves.length === 0) {
      break;
    }
    const move = moves[step % moves.length];
    if (move === undefined) {
      break;
    }
    const next = apply(played, move.playerId, move.command, createRng(50 + step));
    if (!next.ok) {
      continue;
    }
    played = next.state;
    states.push(played);
  }
  return states;
}

function viewersFor(state: GameState): ViewerJson[] {
  return [
    ...state.players.map((player) => ({ kind: "player" as const, seat: player.id })),
    { kind: "spectator" as const },
  ];
}

function assertSnapshotSpectator(state: GameState): void {
  const snapshot = buildSnapshot(
    {
      code: "TEST",
      hostId: state.players[0]?.id ?? "A",
      started: true,
      seats: state.players.map((player) => ({
        id: player.id,
        name: player.id,
        connected: true,
        bot: false,
      })),
      game: state,
      log: [],
    },
    "spectator-1",
    "spectator",
  );
  if (snapshot.you?.role !== "spectator") {
    fail("spectator snapshot missing spectator role");
  }
  if ((snapshot.you?.cards.length ?? 0) !== 0) {
    fail("spectator snapshot exposed cards");
  }
  if (snapshot.you?.exchangeDrawn !== null) {
    fail("spectator snapshot exposed exchange draws");
  }
  const leaked = findLeakedCardIds(snapshot, hiddenIdsForViewer(state, null));
  if (leaked.length > 0) {
    fail(`spectator snapshot leaked ${leaked.join(",")}`);
  }
  for (const player of state.players) {
    const snap = snapshot.players.find((entry) => entry.id === player.id);
    if (snap === undefined) {
      fail(`spectator snapshot missing ${player.id}`);
    }
    if (snap.coins !== player.coins) {
      fail("spectator snapshot coin mismatch");
    }
    if (snap.influenceCount !== player.influences.length) {
      fail("spectator snapshot influenceCount mismatch");
    }
    if (snap.revealed.length !== player.revealed.length) {
      fail("spectator snapshot revealed mismatch");
    }
  }
}

function main(): void {
  const states = collectStates();
  const cases: CaseJson[] = [];
  for (const state of states) {
    for (const viewer of viewersFor(state)) {
      cases.push({ state, viewer });
    }
    const permuted: GameState = { ...state, deck: permute(state.deck, 99) };
    for (const viewer of viewersFor(state)) {
      cases.push({ state: permuted, viewer });
    }
    const seat = state.players[0]?.id;
    if (seat !== undefined) {
      const swapped = swapOpponentSecrets(state, seat);
      cases.push({ state: swapped, viewer: { kind: "player", seat } });
      cases.push({ state: swapped, viewer: { kind: "spectator" } });
    }
    assertSnapshotSpectator(state);
  }

  const views = leanProject(cases);
  if (views.length !== cases.length) {
    fail(`Lean returned ${views.length} views for ${cases.length} cases`);
  }

  let compared = 0;
  for (let i = 0; i < cases.length; i += 1) {
    const item = cases[i];
    const leanView = views[i];
    if (item === undefined || leanView === undefined) {
      fail("missing case");
    }
    const expected = expectedView(item.state, item.viewer);
    if (!deepEqual(leanView, expected)) {
      fail(
        `projection mismatch for viewer ${JSON.stringify(item.viewer)} phase ${item.state.phase.kind}\n` +
          `lean=${JSON.stringify(leanView)}\n` +
          `repo=${JSON.stringify(expected)}`,
      );
    }
    compared += 1;
  }

  // Runtime non-interference: swapping opponent secrets must not change the viewer.
  for (const state of states) {
    for (const player of state.players) {
      const swapped = swapOpponentSecrets(state, player.id);
      const before = projectStateForPlayer(state, player.id);
      const after = projectStateForPlayer(swapped, player.id);
      if (!deepEqual(before, after)) {
        fail(`repo projection leaked opponent secrets for ${player.id}`);
      }
    }
    const specBefore = spectatorProject(state);
    const specAfter = spectatorProject({
      ...state,
      deck: permute(state.deck, 123),
      players: state.players.map((player) => ({
        ...player,
        influences: player.influences.map((card, idx) => ({
          id: `hidden-${player.id}-${idx}` as Card["id"],
          role: "duke" as Role,
        })),
      })),
    });
    if (!deepEqual(specBefore, specAfter)) {
      fail("spectator projection depended on hidden cards");
    }
  }

  console.log(
    `CONFORMANCE PASS: ${compared} Lean/repo projections across ${states.length} states`,
  );
}

main();
