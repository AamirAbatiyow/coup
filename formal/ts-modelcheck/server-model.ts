import * as fc from "fast-check";
import { fail } from "./assertions.ts";
import { oracleApply } from "./oracle/apply.ts";
import { oracleCreateGame } from "./oracle/create.ts";
import { oracleLegalMoves } from "./oracle/observe.ts";
import { oracleCreateRng } from "./oracle/rng.ts";
import type { OracleCommand, OracleRng, OracleState } from "./oracle/types.ts";
import {
  assertServerObservables,
  createStartedTable,
  snapshotFingerprint,
  submitCommand,
  type LiveServer,
  type RealClient,
} from "./server-real.ts";
import { serverIntentArb, type RawIntent } from "./engine-model.ts";

export type ServerModel = {
  state: OracleState;
  rng: OracleRng;
  processed: Map<string, { ok: boolean; code?: string }>;
  lastCommandId: string | null;
  lastPlayerId: string | null;
  lastCommand: OracleCommand | null;
  commandSeq: number;
  steps: number;
};

export type ServerReal = {
  clients: RealClient[];
  spectator: RealClient;
  playerIds: string[];
};

function playerIdAt(ids: readonly string[], slot: number): string {
  const id = ids[slot % ids.length];
  if (id === undefined) {
    fail("server table has no players");
  }
  return id;
}

function resolveIntent(
  model: ServerModel,
  intent: RawIntent,
): { playerId: string; command: OracleCommand } {
  const legal = oracleLegalMoves(model.state);
  if (intent.preferLegal && legal.length > 0 && model.state.phase.kind !== "gameOver") {
    const move = legal[intent.selector % legal.length];
    if (move === undefined) {
      fail("missing legal oracle move");
    }
    return { playerId: move.playerId, command: move.command };
  }
  const ids = model.state.players.map((player) => player.id);
  const playerId = playerIdAt(ids, intent.playerSlot);
  const target = playerIdAt(ids, intent.targetSlot);
  switch (intent.kind) {
    case "coup":
    case "assassinate":
    case "steal":
      return { playerId, command: { kind: intent.kind, target } };
    case "block":
      return { playerId, command: { kind: "block", role: intent.role } };
    case "prove":
    case "reveal":
      return {
        playerId,
        command: { kind: intent.kind, influenceIndex: intent.influenceIndex },
      };
    case "returnCards":
      return {
        playerId,
        command: {
          kind: "returnCards",
          cardIds: [`card-${intent.cardA % 15}`, `card-${intent.cardB % 15}`],
        },
      };
    default:
      return { playerId, command: { kind: intent.kind } };
  }
}

async function waitForBroadcast(
  real: ServerReal,
  before: number[],
  spectatorBefore: number,
): Promise<void> {
  for (let i = 0; i < real.clients.length; i += 1) {
    const client = real.clients[i];
    const seq = before[i];
    if (client === undefined || seq === undefined) {
      continue;
    }
    await client.waitFor(() => client.snapshotSeq > seq, "broadcast snapshot");
  }
  await real.spectator.waitFor(
    () => real.spectator.snapshotSeq > spectatorBefore,
    "spectator broadcast",
  );
}

export class ServerStepCommand implements fc.AsyncCommand<ServerModel, ServerReal> {
  private label = "server-step";

  constructor(readonly intent: RawIntent) {}

  check(): boolean {
    return true;
  }

  async run(model: ServerModel, real: ServerReal): Promise<void> {
    const resolved = resolveIntent(model, this.intent);
    model.commandSeq += 1;
    const commandId = `cmd-${String(model.commandSeq).padStart(4, "0")}-${resolved.playerId.slice(-6)}`;
    this.label = `${resolved.playerId}:${commandId}:${JSON.stringify(resolved.command)}`;
    const client = real.clients.find((entry) => entry.playerId === resolved.playerId);
    if (client === undefined) {
      fail(`no client for ${resolved.playerId}`);
    }
    const beforePrints = real.clients.map((entry) => snapshotFingerprint(entry.snapshot));
    const spectatorPrint = snapshotFingerprint(real.spectator.snapshot);
    const seqs = real.clients.map((entry) => entry.snapshotSeq);
    const spectatorSeq = real.spectator.snapshotSeq;
    const coinsBefore = model.state.players.map((player) => player.coins);

    const oracleResult = oracleApply(
      model.state,
      resolved.playerId,
      resolved.command,
      model.rng,
    );
    const key = `${resolved.playerId}:${commandId}`;
    const wire = await submitCommand(client, resolved.command, commandId);

    if (oracleResult.ok !== wire.ok) {
      fail(
        `${this.label}: oracle ok=${oracleResult.ok} server ok=${wire.ok} code=${wire.code ?? ""}`,
      );
    }
    if (!oracleResult.ok) {
      model.processed.set(key, { ok: false, code: oracleResult.code });
      if (wire.code !== oracleResult.code) {
        fail(`${this.label}: server reject ${wire.code} != oracle ${oracleResult.code}`);
      }
    } else {
      model.state = oracleResult.state;
      model.processed.set(key, { ok: true });
      await waitForBroadcast(real, seqs, spectatorSeq);
    }

    model.lastCommandId = commandId;
    model.lastPlayerId = resolved.playerId;
    model.lastCommand = resolved.command;
    model.steps += 1;
    assertServerObservables(real.clients, real.spectator, model.state);

    if (!oracleResult.ok) {
      const afterPrints = real.clients.map((entry) => snapshotFingerprint(entry.snapshot));
      if (JSON.stringify(beforePrints) !== JSON.stringify(afterPrints)) {
        fail(`${this.label}: rejected command mutated a player snapshot`);
      }
      if (snapshotFingerprint(real.spectator.snapshot) !== spectatorPrint) {
        fail(`${this.label}: rejected command mutated the spectator snapshot`);
      }
    } else {
      for (const player of model.state.players) {
        if (player.coins < 0) {
          fail(`${this.label}: negative coins after success`);
        }
      }
      const coinsAfter = model.state.players.map((player) => player.coins);
      if (coinsBefore.length !== coinsAfter.length) {
        fail(`${this.label}: player count changed`);
      }
    }
  }

  toString(): string {
    return this.label;
  }
}

export class DuplicateCommand implements fc.AsyncCommand<ServerModel, ServerReal> {
  check(model: Readonly<ServerModel>): boolean {
    return model.lastCommandId !== null && model.lastPlayerId !== null && model.lastCommand !== null;
  }

  async run(model: ServerModel, real: ServerReal): Promise<void> {
    const commandId = model.lastCommandId;
    const playerId = model.lastPlayerId;
    const command = model.lastCommand;
    if (commandId === null || playerId === null || command === null) {
      return;
    }
    const client = real.clients.find((entry) => entry.playerId === playerId);
    if (client === undefined) {
      fail(`no client for duplicate ${playerId}`);
    }
    const beforeState = JSON.stringify(model.state);
    const beforePrints = real.clients.map((entry) => snapshotFingerprint(entry.snapshot));
    const spectatorPrint = snapshotFingerprint(real.spectator.snapshot);
    const prior = model.processed.get(`${playerId}:${commandId}`);
    const errorCount = client.errors.length;
    const seq = client.snapshotSeq;
    client.command(command, commandId);
    await client.waitFor(
      () => client.snapshotSeq > seq || client.errors.length > errorCount,
      "duplicate command reply",
    );
    if (JSON.stringify(model.state) !== beforeState) {
      fail("duplicate command mutated the oracle model");
    }
    const afterPrints = real.clients.map((entry) => snapshotFingerprint(entry.snapshot));
    if (JSON.stringify(beforePrints) !== JSON.stringify(afterPrints)) {
      fail(`duplicate commandId ${commandId} mutated a player snapshot`);
    }
    if (snapshotFingerprint(real.spectator.snapshot) !== spectatorPrint) {
      fail(`duplicate commandId ${commandId} mutated the spectator snapshot`);
    }
    if (prior?.ok === false && client.errors.length === errorCount) {
      fail(`duplicate failed commandId ${commandId} did not replay the error`);
    }
    assertServerObservables(real.clients, real.spectator, model.state);
    model.steps += 1;
  }

  toString(): string {
    return `duplicate(${this.check.name})`;
  }
}

export function serverCommands(): fc.Arbitrary<fc.AsyncCommand<ServerModel, ServerReal>>[] {
  return [
    serverIntentArb.map((intent) => new ServerStepCommand(intent)),
    fc.constant(new DuplicateCommand()),
  ];
}

export async function freshServerSetup(
  server: LiveServer,
  playerCount: number,
  seed: number,
): Promise<{ model: ServerModel; real: ServerReal }> {
  const table = await createStartedTable(server, playerCount);
  const rng = oracleCreateRng(seed);
  const state = oracleCreateGame({ playerIds: table.playerIds, rng });
  const model: ServerModel = {
    state,
    rng,
    processed: new Map(),
    lastCommandId: null,
    lastPlayerId: null,
    lastCommand: null,
    commandSeq: 0,
    steps: 0,
  };
  const real: ServerReal = table;
  assertServerObservables(real.clients, real.spectator, model.state);
  return { model, real };
}

export function closeTable(real: ServerReal): void {
  for (const client of real.clients) {
    client.close();
  }
  real.spectator.close();
}
