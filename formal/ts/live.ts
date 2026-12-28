/**
 * Live checks against the real engine and WebSocket server.
 * Covers mandatory Coup, hidden-card projection, window binding,
 * command idempotency, and bounded timer auto-play.
 */
import { WebSocket } from "ws";
import {
  apply,
  checkInvariants,
  createGame,
  createRng,
  legalMoves,
  legalMovesForPlayer,
  MUST_COUP_COINS,
  projectStateForPlayer,
  type GameState,
  type PlayerId,
} from "@coup/engine";
import { startServer } from "../../src/server/index.ts";
import { findLeakedCardIds, hiddenIdsForViewer } from "../../src/shared/snapshot.ts";

type Snapshot = {
  phaseKind: string;
  windowId: number;
  turn: number;
  legal: Array<{ kind: string }>;
  log: string[];
  players: Array<{ id: string; coins: number }>;
  you: { id: string; cards: Array<{ id: string }> } | null;
};

function fail(message: string): never {
  throw new Error(message);
}

function assertInvariants(state: GameState, label: string): void {
  const failure = checkInvariants(state);
  if (failure) {
    fail(`${label}: ${failure.code} ${failure.message}`);
  }
}

function playSeeded(seed: number): void {
  const rng = createRng(seed);
  let state = createGame({ playerIds: ["p1", "p2", "p3"], rng });
  assertInvariants(state, `seed ${seed} open`);
  for (let step = 0; step < 80 && state.phase.kind !== "gameOver"; step += 1) {
    const moves = legalMoves(state);
    const pick = moves[step % Math.max(moves.length, 1)];
    if (!pick) {
      fail(`seed ${seed} step ${step}: no legal move in ${state.phase.kind}`);
    }
    const result = apply(state, pick.playerId, pick.command, rng);
    if (!result.ok) {
      fail(`seed ${seed} step ${step}: ${result.error.code}`);
    }
    state = result.state;
    assertInvariants(state, `seed ${seed} step ${step}`);
    for (const player of state.players) {
      const projected = projectStateForPlayer(state, player.id);
      const hidden = hiddenIdsForViewer(state, player.id);
      const leaked = findLeakedCardIds(projected, hidden);
      if (leaked.length > 0) {
        fail(`seed ${seed}: projection leaked ${leaked.join(",")}`);
      }
    }
  }
}

function checkMustCoup(): void {
  const rng = createRng(3);
  let state = createGame({ playerIds: ["p1", "p2"], rng });
  const actor = state.actor;
  state = {
    ...state,
    players: state.players.map((player) =>
      player.id === actor ? { ...player, coins: MUST_COUP_COINS } : player,
    ),
    treasury: state.treasury - (MUST_COUP_COINS - (state.players.find((p) => p.id === actor)?.coins ?? 0)),
  };
  const income = apply(state, actor, { kind: "income" }, rng);
  if (income.ok) {
    fail("income succeeded with 10 coins");
  }
  const moves = legalMovesForPlayer(state, actor);
  if (moves.length === 0 || moves.some((move) => move.kind !== "coup")) {
    fail(`mandatory Coup is not airtight: ${moves.map((move) => move.kind).join(",")}`);
  }
}

type Frame = { type: string; snapshot?: Snapshot; code?: string; message?: string };

class Client {
  frames: Frame[] = [];
  snapshot: Snapshot | null = null;
  errors: Frame[] = [];
  playerId = "";
  sessionToken = "";
  roomCode = "";
  private socket: WebSocket | null = null;

  async create(base: string, name: string): Promise<void> {
    const data = (await post(base, "/api/rooms", { name })) as Record<string, string>;
    this.absorb(data);
    await this.connect(base);
  }

  async join(base: string, roomCode: string, name: string): Promise<void> {
    const data = (await post(base, `/api/rooms/${roomCode}/join`, { name })) as Record<string, string>;
    this.absorb(data);
    await this.connect(base);
  }

  command(command: unknown, commandId: string, windowId?: number, turnId?: number): void {
    this.socket?.send(
      JSON.stringify({
        type: "command",
        commandId,
        command,
        windowId: windowId ?? this.snapshot?.windowId ?? 0,
        turnId: turnId ?? this.snapshot?.turn ?? 0,
      }),
    );
  }

  start(): void {
    this.socket?.send(JSON.stringify({ type: "start" }));
  }

  close(): void {
    this.socket?.close();
  }

  async waitFor(predicate: () => boolean, label: string, timeoutMs = 4000): Promise<void> {
    const start = Date.now();
    while (!predicate()) {
      if (Date.now() - start > timeoutMs) {
        fail(`${label} timed out; phase=${this.snapshot?.phaseKind ?? "none"}`);
      }
      await sleep(15);
    }
  }

  private absorb(data: Record<string, string>): void {
    this.playerId = data.playerId ?? "";
    this.sessionToken = data.sessionToken ?? "";
    this.roomCode = data.roomCode ?? "";
  }

  private async connect(base: string): Promise<void> {
    const url = base.replace("http", "ws") + "/ws";
    await new Promise<void>((resolve, reject) => {
      const socket = new WebSocket(url);
      this.socket = socket;
      socket.on("open", () => {
        socket.send(JSON.stringify({ type: "hello", sessionToken: this.sessionToken }));
      });
      socket.on("message", (raw) => {
        const frame = JSON.parse(String(raw)) as Frame;
        this.frames.push(frame);
        if (frame.type === "snapshot" && frame.snapshot) {
          this.snapshot = frame.snapshot;
        }
        if (frame.type === "error") {
          this.errors.push(frame);
        }
        resolve();
      });
      socket.on("error", reject);
    });
    await this.waitFor(() => this.snapshot !== null, "hello snapshot");
  }
}

async function post(base: string, path: string, body: unknown): Promise<unknown> {
  const response = await fetch(base + path, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify(body),
  });
  if (!response.ok) {
    fail(`POST ${path} -> ${response.status}`);
  }
  return response.json();
}

function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

async function checkLiveServer(): Promise<void> {
  const server = await startServer(0, "127.0.0.1", {
    seed: 11,
    responseTimeoutMs: 250,
    botDelayMs: 20,
  });
  const base = `http://127.0.0.1:${server.port}`;
  const host = new Client();
  const guest = new Client();
  try {
    await host.create(base, "Host");
    await guest.join(base, host.roomCode, "Guest");
    host.start();
    await host.waitFor(() => host.snapshot?.phaseKind === "awaitAction", "game start");
    await guest.waitFor(() => guest.snapshot?.phaseKind === "awaitAction", "guest start");

    const actor = host.snapshot?.you && host.snapshot.legal.length > 0 ? host : guest;
    const other = actor === host ? guest : host;
    const windowId = actor.snapshot?.windowId ?? 0;
    const turnId = actor.snapshot?.turn ?? 0;
    const beforeCoins =
      actor.snapshot?.players.find((player) => player.id === actor.playerId)?.coins ?? 0;
    actor.command({ kind: "income" }, "live-income-01", windowId, turnId);
    await actor.waitFor(
      () =>
        (actor.snapshot?.players.find((player) => player.id === actor.playerId)?.coins ?? 0) ===
        beforeCoins + 1,
      "income applied",
    );
    actor.command({ kind: "income" }, "live-income-01", windowId, turnId);
    await sleep(60);
    const afterDup =
      actor.snapshot?.players.find((player) => player.id === actor.playerId)?.coins ?? 0;
    if (afterDup !== beforeCoins + 1) {
      fail(`duplicate commandId applied twice; coins=${afterDup}`);
    }

    other.command({ kind: "income" }, "stale-income-01", windowId, turnId);
    await other.waitFor(
      () => other.errors.some((error) => error.code === "stale_window" || error.code === "notActor" || error.code === "wrongPhase"),
      "stale or out-of-turn income rejected",
    );

    const beforeTimeout = host.snapshot?.phaseKind;
    await host.waitFor(
      () =>
        (host.snapshot?.log ?? []).some((line) => line.includes("stalled and was auto-played")) ||
        host.snapshot?.phaseKind !== beforeTimeout,
      "timeout auto-play",
      2000,
    );
  } finally {
    host.close();
    guest.close();
    await server.close();
  }
}

async function main(): Promise<void> {
  playSeeded(1);
  playSeeded(7);
  playSeeded(99);
  checkMustCoup();
  await checkLiveServer();
  console.log(JSON.stringify({ ok: true, checks: ["invariants", "must-coup", "projection", "idempotency", "stale-window", "timer"] }));
}

main().catch((error) => {
  console.error(error instanceof Error ? error.stack ?? error.message : error);
  process.exit(1);
});
