import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import {
  hiddenCardIdsForViewer,
  isCardId,
  isPlayerId,
  isRole,
  projectStateForPlayer,
  type Card,
  type GameState,
  type Phase,
  type PlayerId,
  type PlayerState,
  type Role,
} from "@coup/engine";
import {
  assertNoHiddenLeak,
  buildSnapshot,
  findLeakedCardIds,
  hiddenIdsForViewer,
  type RoomView,
} from "../../../src/shared/snapshot.ts";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");

type Json = null | boolean | number | string | Json[] | { [key: string]: Json };

type TraceFile = {
  counterexample: {
    state: Array<[number, Record<string, Json>]>;
  };
};

function asRecord(value: Json, label: string): Record<string, Json> {
  if (value === null || typeof value !== "object" || Array.isArray(value)) {
    throw new Error(`${label} is not an object`);
  }
  return value;
}

function asArray(value: Json, label: string): Json[] {
  if (!Array.isArray(value)) {
    throw new Error(`${label} is not an array`);
  }
  return value;
}

function asString(value: Json, label: string): string {
  if (typeof value !== "string") {
    throw new Error(`${label} is not a string`);
  }
  return value;
}

function asNumber(value: Json, label: string): number {
  if (typeof value !== "number") {
    throw new Error(`${label} is not a number`);
  }
  return value;
}

function asBoolean(value: Json, label: string): boolean {
  if (typeof value !== "boolean") {
    throw new Error(`${label} is not a boolean`);
  }
  return value;
}

function pid(value: string): PlayerId {
  if (!isPlayerId(value)) {
    throw new Error(`bad player id ${value}`);
  }
  return value;
}

function cardOf(value: Json): Card {
  const rec = asRecord(value, "card");
  const id = asString(rec.id ?? null, "card.id");
  const role = asString(rec.role ?? null, "card.role");
  if (!isCardId(id) || !isRole(role)) {
    throw new Error(`bad card ${id}/${role}`);
  }
  return { id, role };
}

function cardsOf(value: Json, label: string): Card[] {
  return asArray(value, label).map(cardOf);
}

function actionOf(value: Json): Phase extends { action: infer A } ? A : never {
  const rec = asRecord(value, "action");
  const kind = asString(rec.kind ?? null, "action.kind");
  if (kind === "coup" || kind === "assassinate" || kind === "steal") {
    return { kind, target: pid(asString(rec.target ?? null, "action.target")) } as never;
  }
  if (
    kind === "income" ||
    kind === "foreignAid" ||
    kind === "tax" ||
    kind === "exchange"
  ) {
    return { kind } as never;
  }
  throw new Error(`bad action ${kind}`);
}

function phaseOf(value: Json): Phase {
  const rec = asRecord(value, "phase");
  const kind = asString(rec.kind ?? null, "phase.kind");
  switch (kind) {
    case "awaitAction":
      return { kind, actor: pid(asString(rec.actor ?? null, "actor")) };
    case "awaitActionChallenge":
      return {
        kind,
        actor: pid(asString(rec.actor ?? null, "actor")),
        action: actionOf(rec.action ?? null),
        claimedRole: roleOf(rec.claimedRole ?? null),
        pending: asArray(rec.pending ?? null, "pending").map((id) =>
          pid(asString(id, "pending id")),
        ),
      };
    case "awaitProve":
      return {
        kind,
        claimant: pid(asString(rec.claimant ?? null, "claimant")),
        challenger: pid(asString(rec.challenger ?? null, "challenger")),
        claimedRole: roleOf(rec.claimedRole ?? null),
        source: asString(rec.source ?? null, "source") as "action" | "block",
        action: actionOf(rec.action ?? null),
        actor: pid(asString(rec.actor ?? null, "actor")),
      };
    case "awaitBlock":
      return {
        kind,
        actor: pid(asString(rec.actor ?? null, "actor")),
        action: actionOf(rec.action ?? null),
        pending: asArray(rec.pending ?? null, "pending").map((id) =>
          pid(asString(id, "pending id")),
        ),
      };
    case "awaitBlockChallenge":
      return {
        kind,
        actor: pid(asString(rec.actor ?? null, "actor")),
        action: actionOf(rec.action ?? null),
        blocker: pid(asString(rec.blocker ?? null, "blocker")),
        claimedRole: roleOf(rec.claimedRole ?? null),
        pending: asArray(rec.pending ?? null, "pending").map((id) =>
          pid(asString(id, "pending id")),
        ),
      };
    case "awaitLoseInfluence":
      return {
        kind,
        actor: pid(asString(rec.actor ?? null, "actor")),
        player: pid(asString(rec.player ?? null, "player")),
        then: rec.then as Phase extends { then: infer T } ? T : never,
      };
    case "awaitExchange":
      return {
        kind,
        actor: pid(asString(rec.actor ?? null, "actor")),
        drawn: cardsOf(rec.drawn ?? null, "drawn"),
      };
    case "gameOver":
      return { kind, winner: pid(asString(rec.winner ?? null, "winner")) };
    default:
      throw new Error(`bad phase ${kind}`);
  }
}

function roleOf(value: Json): Role {
  const role = asString(value, "role");
  if (!isRole(role)) {
    throw new Error(`bad role ${role}`);
  }
  return role;
}

function gameOf(value: Json): GameState | null {
  const rec = asRecord(value, "game");
  if (rec.present === false) {
    return null;
  }
  const players: PlayerState[] = asArray(rec.players ?? null, "players").map((entry) => {
    const player = asRecord(entry, "player");
    return {
      id: pid(asString(player.id ?? null, "player.id")),
      coins: asNumber(player.coins ?? null, "coins"),
      influences: cardsOf(player.influences ?? null, "influences"),
      revealed: cardsOf(player.revealed ?? null, "revealed"),
    };
  });
  return {
    players,
    deck: cardsOf(rec.deck ?? null, "deck"),
    treasury: asNumber(rec.treasury ?? null, "treasury"),
    bank: asNumber(rec.bank ?? null, "bank"),
    phase: phaseOf(rec.phase ?? null),
    actor: pid(asString(rec.actor ?? null, "actor")),
    turn: asNumber(rec.turn ?? null, "turn"),
  };
}

function roomOf(state: Record<string, Json>, game: GameState | null): RoomView {
  const room = asRecord(state.room ?? null, "room");
  const seats = asArray(room.seats ?? null, "seats").map((entry) => {
    const seat = asRecord(entry, "seat");
    return {
      id: asString(seat.id ?? null, "seat.id"),
      name: asString(seat.name ?? null, "seat.name"),
      connected: asBoolean(seat.connected ?? null, "connected"),
      bot: asBoolean(seat.bot ?? null, "bot"),
    };
  });
  return {
    code: "ABCD",
    hostId: "A",
    started: asBoolean(room.started ?? null, "started"),
    seats,
    game,
    log: game ? ["table"] : ["Waiting in lobby."],
    windowId: game ? game.turn : 0,
    tableEvents: [],
  };
}

function allowedObs(game: GameState, viewer: "A" | "B" | "S"): string {
  if (viewer === "S") {
    return JSON.stringify(game.players.map((player) => player.revealed));
  }
  const self = game.players.find((player) => player.id === viewer);
  const drawn =
    game.phase.kind === "awaitExchange" && game.phase.actor === viewer
      ? game.phase.drawn
      : [];
  return JSON.stringify({
    own: self?.influences ?? [],
    revealed: game.players.map((player) => player.revealed),
    drawn,
  });
}

function checkGame(game: GameState, room: RoomView, label: string): void {
  for (const viewer of ["A", "B"] as const) {
    const projected = projectStateForPlayer(game, pid(viewer));
    const hidden = hiddenCardIdsForViewer(game, pid(viewer));
    const projectedJson = JSON.stringify(projected);
    for (const id of hidden) {
      assert.equal(
        projectedJson.includes(`"${id}"`),
        false,
        `${label} ${viewer} engine projection leaked ${id}`,
      );
    }
    const snapshot = buildSnapshot(room, viewer, "player");
    const frame = { type: "snapshot", snapshot };
    assertNoHiddenLeak(frame, game, viewer);
    const leaked = findLeakedCardIds(frame, hiddenIdsForViewer(game, viewer));
    assert.deepEqual(leaked, [], `${label} ${viewer} snapshot leaked`);
    const own = game.players.find((player) => player.id === viewer);
    for (const card of own?.influences ?? []) {
      assert.equal(
        JSON.stringify(snapshot.you).includes(`"${card.id}"`),
        true,
        `${label} ${viewer} should see own card ${card.id}`,
      );
    }
    if (game.phase.kind === "awaitExchange" && game.phase.actor !== viewer) {
      for (const card of game.phase.drawn) {
        assert.equal(
          JSON.stringify(snapshot).includes(`"${card.id}"`),
          false,
          `${label} ${viewer} saw exchange draw ${card.id}`,
        );
      }
    }
  }
  const spectator = buildSnapshot(room, "S", "spectator");
  const specFrame = { type: "snapshot", snapshot: spectator };
  assertNoHiddenLeak(specFrame, game, null);
  assert.deepEqual(spectator.you?.cards, []);
  assert.equal(spectator.you?.exchangeDrawn, null);
  assert.deepEqual(spectator.legal, []);
}

function checkNonInterference(g1: GameState, g2: GameState, room1: RoomView, room2: RoomView): void {
  for (const viewer of ["A", "B", "S"] as const) {
    if (allowedObs(g1, viewer) !== allowedObs(g2, viewer)) {
      continue;
    }
    if (viewer === "S") {
      assert.deepEqual(
        buildSnapshot(room1, "S", "spectator"),
        buildSnapshot(room2, "S", "spectator"),
      );
      continue;
    }
    assert.deepEqual(
      projectStateForPlayer(g1, pid(viewer)),
      projectStateForPlayer(g2, pid(viewer)),
      `engine projection for ${viewer} changed under hidden permutation`,
    );
    assert.deepEqual(
      buildSnapshot(room1, viewer, "player"),
      buildSnapshot(room2, viewer, "player"),
      `wire snapshot for ${viewer} changed under hidden permutation`,
    );
  }
}

function replay(path: string): { states: number; phases: Set<string> } {
  const trace = JSON.parse(readFileSync(path, "utf8")) as TraceFile;
  const phases = new Set<string>();
  for (const [, raw] of trace.counterexample.state) {
    const started = asBoolean(asRecord(raw.room ?? null, "room").started ?? null, "started");
    const g1 = gameOf(raw.g1 ?? null);
    const g2 = gameOf(raw.g2 ?? null);
    const room1 = roomOf(raw, g1);
    const room2 = roomOf(raw, g2);
    if (!started || g1 === null || g2 === null) {
      phases.add("lobby");
      const snap = buildSnapshot(room1, "A", "player");
      assert.equal(snap.phaseKind, "lobby");
      assert.deepEqual(snap.you?.cards, []);
      const spec = buildSnapshot(room1, "S", "spectator");
      assert.deepEqual(spec.you?.cards, []);
      continue;
    }
    phases.add(g1.phase.kind);
    if (asBoolean(asRecord(raw.room ?? null, "room").didReconnect ?? null, "didReconnect")) {
      phases.add("reconnect");
    }
    if (asBoolean(asRecord(raw.room ?? null, "room").didSpectate ?? null, "didSpectate")) {
      phases.add("spectator");
    }
    checkGame(g1, room1, `g1/${g1.phase.kind}`);
    checkGame(g2, room2, `g2/${g2.phase.kind}`);
    checkNonInterference(g1, g2, room1, room2);
  }
  return { states: trace.counterexample.state.length, phases };
}

const tourPath = process.argv[2] ?? join(ROOT, "traces", "tour.json");
const mutantPath = process.argv[3] ?? join(ROOT, "traces", "mutant-counterexample.json");

const tour = replay(tourPath);
const required = [
  "lobby",
  "awaitAction",
  "awaitActionChallenge",
  "awaitProve",
  "awaitBlock",
  "awaitBlockChallenge",
  "awaitLoseInfluence",
  "awaitExchange",
  "reconnect",
  "spectator",
];
for (const phase of required) {
  assert.equal(tour.phases.has(phase), true, `tour missed ${phase}`);
}

const mutant = JSON.parse(readFileSync(mutantPath, "utf8")) as TraceFile;
assert.equal(mutant.counterexample.state.length >= 2, true);
const leakedState = mutant.counterexample.state[mutant.counterexample.state.length - 1]?.[1];
if (!leakedState) {
  throw new Error("missing mutant state");
}
const leakedGame = gameOf(leakedState.g1 ?? null);
if (!leakedGame) {
  throw new Error("mutant counterexample never left the lobby");
}
checkGame(leakedGame, roomOf(leakedState, leakedGame), "mutant-ce-real-projection");

console.log(
  JSON.stringify(
    {
      tourStates: tour.states,
      phases: [...tour.phases].sort(),
      mutantStates: mutant.counterexample.state.length,
      realProjectionCleanOnMutantState: true,
    },
    null,
    2,
  ),
);
