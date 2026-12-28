import { startServer } from "../../src/server/index.ts";
import {
  findLeakedCardIds,
  type TableSnapshot,
} from "../../src/shared/snapshot.ts";
import {
  oracleHiddenIdsForViewer,
  oracleSpectatorHiddenIds,
} from "./oracle/observe.ts";
import type { OracleState } from "./oracle/types.ts";

type Frame = {
  type: string;
  snapshot?: TableSnapshot;
  code?: string;
  message?: string;
  playerId?: string;
};

export type JoinResult = {
  roomCode: string;
  playerId: string;
  sessionToken: string;
};

async function post(base: string, path: string, body: unknown): Promise<Record<string, unknown>> {
  const response = await fetch(`${base}${path}`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify(body),
  });
  const data = (await response.json()) as Record<string, unknown>;
  if (!response.ok) {
    throw new Error(`HTTP ${response.status} ${path}: ${JSON.stringify(data)}`);
  }
  return data;
}

function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => {
    setTimeout(resolve, ms);
  });
}

export class RealClient {
  readonly name: string;
  playerId = "";
  sessionToken = "";
  roomCode = "";
  snapshot: TableSnapshot | null = null;
  snapshotSeq = 0;
  errors: Frame[] = [];
  frames: Frame[] = [];
  private socket: WebSocket | null = null;

  constructor(name: string) {
    this.name = name;
  }

  absorb(data: Record<string, unknown>): void {
    this.playerId = String(data.playerId ?? "");
    this.sessionToken = String(data.sessionToken ?? "");
    this.roomCode = String(data.roomCode ?? "");
  }

  async connect(base: string): Promise<void> {
    const url = `${base.replace("http", "ws")}/ws`;
    const before = this.snapshotSeq;
    await new Promise<void>((resolve, reject) => {
      const socket = new WebSocket(url);
      this.socket = socket;
      const timer = setTimeout(() => reject(new Error(`${this.name} websocket timeout`)), 5000);
      socket.addEventListener("open", () => {
        socket.send(JSON.stringify({ type: "hello", sessionToken: this.sessionToken }));
      });
      socket.addEventListener("message", (event) => {
        const frame = JSON.parse(String(event.data)) as Frame;
        this.frames.push(frame);
        if (frame.type === "error") {
          this.errors.push(frame);
        }
        if (frame.type === "welcome" && frame.playerId) {
          this.playerId = frame.playerId;
        }
        if (frame.type === "snapshot" && frame.snapshot) {
          this.snapshot = frame.snapshot;
          this.snapshotSeq += 1;
          if (this.snapshotSeq > before) {
            clearTimeout(timer);
            resolve();
          }
        }
      });
      socket.addEventListener("error", () => {
        clearTimeout(timer);
        reject(new Error(`${this.name} websocket error`));
      });
    });
    await this.waitFor(() => this.snapshotSeq > before, "fresh snapshot");
  }

  send(payload: unknown): void {
    this.socket?.send(JSON.stringify(payload));
  }

  command(command: unknown, commandId: string): void {
    this.send({ type: "command", commandId, command });
  }

  close(): void {
    this.socket?.close();
    this.socket = null;
  }

  async waitFor(predicate: () => boolean, label: string, timeoutMs = 4000): Promise<void> {
    const start = Date.now();
    while (!predicate()) {
      if (Date.now() - start > timeoutMs) {
        throw new Error(
          `${this.name} timed out waiting for ${label}; phase=${this.snapshot?.phaseKind ?? "none"} errors=${this.errors.length}`,
        );
      }
      await sleep(8);
    }
  }
}

export type LiveServer = {
  readonly base: string;
  readonly port: number;
  close(): Promise<void>;
};

export async function bootRealServer(seed: number): Promise<LiveServer> {
  const started = await startServer(0, "127.0.0.1", {
    seed,
    responseTimeoutMs: 0,
    botDelayMs: 60_000,
  });
  return {
    base: `http://127.0.0.1:${started.port}`,
    port: started.port,
    close: started.close,
  };
}

export async function createStartedTable(
  server: LiveServer,
  playerCount: number,
): Promise<{
  clients: RealClient[];
  spectator: RealClient;
  playerIds: string[];
}> {
  const clients: RealClient[] = [];
  const host = new RealClient("Host");
  const created = await post(server.base, "/api/rooms", { name: "Host" });
  host.absorb(created);
  await host.connect(server.base);
  clients.push(host);
  for (let i = 2; i <= playerCount; i += 1) {
    const guest = new RealClient(`P${i}`);
    const joined = await post(server.base, `/api/rooms/${host.roomCode}/join`, {
      name: `P${i}`,
    });
    guest.absorb(joined);
    await guest.connect(server.base);
    clients.push(guest);
  }
  const spectator = new RealClient("Spy");
  const watched = await post(server.base, `/api/rooms/${host.roomCode}/spectate`, {
    name: "Spy",
  });
  spectator.absorb(watched);
  await spectator.connect(server.base);

  const before = host.snapshotSeq;
  host.send({ type: "start" });
  await host.waitFor(() => host.snapshotSeq > before && host.snapshot?.started === true, "start");
  for (const client of clients) {
    await client.waitFor(() => client.snapshot?.started === true, "started snapshot");
  }
  await spectator.waitFor(() => spectator.snapshot?.started === true, "spectator start");
  return {
    clients,
    spectator,
    playerIds: clients.map((client) => client.playerId),
  };
}

export function snapshotFingerprint(snapshot: TableSnapshot | null): string {
  if (snapshot === null) {
    return "null";
  }
  return JSON.stringify({
    phaseKind: snapshot.phaseKind,
    treasury: snapshot.treasury,
    turn: snapshot.turn,
    winnerId: snapshot.winnerId,
    players: snapshot.players.map((player) => ({
      id: player.id,
      coins: player.coins,
      influenceCount: player.influenceCount,
      revealed: player.revealed,
      alive: player.alive,
    })),
    you: snapshot.you,
  });
}

export async function submitCommand(
  client: RealClient,
  command: unknown,
  commandId: string,
): Promise<{ ok: boolean; code?: string }> {
  const errorCount = client.errors.length;
  const seq = client.snapshotSeq;
  client.command(command, commandId);
  await client.waitFor(
    () => client.errors.length > errorCount || client.snapshotSeq > seq,
    `command ${commandId}`,
  );
  if (client.errors.length > errorCount) {
    const last = client.errors[client.errors.length - 1];
    if (last?.code !== undefined) {
      return { ok: false, code: last.code };
    }
    return { ok: false };
  }
  return { ok: true };
}

export function assertServerObservables(
  clients: readonly RealClient[],
  spectator: RealClient,
  oracle: OracleState,
): void {
  for (const client of clients) {
    const snapshot = client.snapshot;
    if (snapshot === null) {
      throw new Error(`${client.name} has no snapshot`);
    }
    const hidden = oracleHiddenIdsForViewer(oracle, client.playerId);
    const leaked = findLeakedCardIds(snapshot, hidden);
    if (leaked.length > 0) {
      throw new Error(`player ${client.playerId} snapshot leaked ${leaked.join(",")}`);
    }
    if (snapshot.treasury !== oracle.treasury) {
      throw new Error(
        `player ${client.playerId} treasury ${snapshot.treasury} != oracle ${oracle.treasury}`,
      );
    }
    if (snapshot.turn !== oracle.turn) {
      throw new Error(`player ${client.playerId} turn ${snapshot.turn} != oracle ${oracle.turn}`);
    }
    if (snapshot.phaseKind !== oracle.phase.kind) {
      throw new Error(
        `player ${client.playerId} phase ${snapshot.phaseKind} != oracle ${oracle.phase.kind}`,
      );
    }
    const winner = oracle.phase.kind === "gameOver" ? oracle.phase.winner : null;
    if (snapshot.winnerId !== winner) {
      throw new Error(`winner ${snapshot.winnerId} != oracle ${winner}`);
    }
    for (const player of oracle.players) {
      const seen = snapshot.players.find((entry) => entry.id === player.id);
      if (seen === undefined) {
        throw new Error(`snapshot missing player ${player.id}`);
      }
      if (seen.coins !== player.coins) {
        throw new Error(`player ${player.id} coins ${seen.coins} != oracle ${player.coins}`);
      }
      if (seen.coins < 0) {
        throw new Error(`player ${player.id} has negative coins ${seen.coins}`);
      }
      if (seen.influenceCount !== player.influences.length) {
        throw new Error(
          `player ${player.id} influenceCount ${seen.influenceCount} != ${player.influences.length}`,
        );
      }
      if (JSON.stringify(seen.revealed) !== JSON.stringify(player.revealed)) {
        throw new Error(`player ${player.id} revealed cards diverged from oracle`);
      }
    }
    const own = oracle.players.find((player) => player.id === client.playerId);
    const ownCards = snapshot.you?.cards ?? [];
    if (own === undefined) {
      throw new Error(`oracle missing viewer ${client.playerId}`);
    }
    if (JSON.stringify(ownCards) !== JSON.stringify(own.influences)) {
      throw new Error(`player ${client.playerId} own cards diverged from oracle`);
    }
    if (oracle.phase.kind === "awaitExchange" && oracle.phase.actor === client.playerId) {
      const drawn = snapshot.you?.exchangeDrawn ?? [];
      if (JSON.stringify(drawn) !== JSON.stringify(oracle.phase.drawn)) {
        throw new Error(`exchange draw leaked or mismatched for actor ${client.playerId}`);
      }
    } else if ((snapshot.you?.exchangeDrawn ?? null) !== null) {
      throw new Error(`non-actor ${client.playerId} received exchange draws`);
    }
  }

  if (spectator.snapshot === null) {
    throw new Error("spectator has no snapshot");
  }
  if ((spectator.snapshot.you?.cards.length ?? 0) !== 0) {
    throw new Error("spectator snapshot included private cards");
  }
  if (spectator.snapshot.you?.exchangeDrawn) {
    throw new Error("spectator snapshot included exchange draws");
  }
  const spectatorLeak = findLeakedCardIds(
    spectator.snapshot,
    oracleSpectatorHiddenIds(oracle),
  );
  if (spectatorLeak.length > 0) {
    throw new Error(`spectator snapshot leaked ${spectatorLeak.join(",")}`);
  }
  if (spectator.snapshot.phaseKind !== oracle.phase.kind) {
    throw new Error(
      `spectator phase ${spectator.snapshot.phaseKind} != oracle ${oracle.phase.kind}`,
    );
  }
  for (const player of oracle.players) {
    const seen = spectator.snapshot.players.find((entry) => entry.id === player.id);
    if (seen === undefined || seen.coins !== player.coins) {
      throw new Error(`spectator coin view diverged for ${player.id}`);
    }
  }
}
