import { createServer, type IncomingMessage, type ServerResponse } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, join, normalize } from "node:path";
import { fileURLToPath } from "node:url";
import { randomBytes } from "node:crypto";
import { WebSocketServer, type WebSocket } from "ws";
import {
  apply,
  createGame,
  createRng,
  isPlayerId,
  legalMoves,
  type Command,
  type GameState,
  type Rng,
} from "@coup/engine";
import { chooseBotCommand, timeoutCommand } from "../bot.ts";
import {
  ClientMessageSchema,
  CreateRoomSchema,
  JoinRoomSchema,
  parseJson,
  RoomCodeSchema,
} from "../shared/protocol.ts";
import { narrateCommand } from "../shared/narrate.ts";
import {
  assertNoHiddenLeak,
  buildSnapshot,
  type RoomView,
} from "../shared/snapshot.ts";
import {
  DEFAULT_BOT_DELAY_MS,
  DEFAULT_RESPONSE_TIMEOUT_MS,
  HTTP_BODY_MAX_BYTES,
  MATCH_CLOCK_WINDOWS,
  MAX_LOG_LINES,
  MAX_PENDING_CLIENT_TASKS,
  MAX_PROCESSED_COMMANDS,
  MAX_SEATS,
  MAX_SPECTATORS,
  RATE_BUCKET_CAPACITY,
  RATE_REFILL_PER_SEC,
} from "./limits.ts";

const ROOT = fileURLToPath(new URL("../..", import.meta.url));
const PUBLIC_DIR = join(ROOT, "public");
const PORT = Number(process.env.PORT ?? "3456");
const HOST = process.env.HOST ?? "0.0.0.0";
const DEFAULT_SEED = process.env.COUP_SEED ? Number(process.env.COUP_SEED) : undefined;
const DEFAULT_TIMEOUT_MS = Number(
  process.env.RESPONSE_TIMEOUT_MS ?? String(DEFAULT_RESPONSE_TIMEOUT_MS),
);
const DEFAULT_BOT_DELAY = Number(process.env.BOT_DELAY_MS ?? String(DEFAULT_BOT_DELAY_MS));

type Role = "player" | "spectator";

type Session = {
  token: string;
  roomCode: string;
  occupantId: string;
  role: Role;
};

type Seat = {
  id: string;
  name: string;
  token: string;
  connected: boolean;
  bot: boolean;
};

type Spectator = {
  id: string;
  name: string;
  token: string;
  connected: boolean;
};

type Processed = {
  ok: boolean;
  code?: string;
  message?: string;
};

type TokenBucket = {
  tokens: number;
  updatedAt: number;
};

type Room = {
  code: string;
  hostId: string;
  seats: Seat[];
  spectators: Spectator[];
  game: GameState | null;
  rng: Rng | null;
  seed: number;
  started: boolean;
  log: string[];
  processed: Map<string, Processed>;
  queue: Promise<void>;
  pendingClient: number;
  pendingTotal: number;
  phaseVersion: number;
  windowDeadlineMs: number | null;
  matchDeadlineMs: number | null;
  botTimer: ReturnType<typeof setTimeout> | null;
  responseTimer: ReturnType<typeof setTimeout> | null;
  matchTimer: ReturnType<typeof setTimeout> | null;
};

export type ServerOptions = {
  seed?: number;
  responseTimeoutMs?: number;
  botDelayMs?: number;
  maxMatchMs?: number;
  rateBucketCapacity?: number;
  rateRefillPerSec?: number;
  maxPendingClientTasks?: number;
};

function newId(prefix: string): string {
  return `${prefix}_${randomBytes(8).toString("hex")}`;
}

function newToken(): string {
  return randomBytes(24).toString("hex");
}

function namesOf(room: Room): Map<string, string> {
  return new Map(room.seats.map((seat) => [seat.id, seat.name]));
}

function enqueue(
  room: Room,
  task: () => void,
  origin: "client" | "internal" = "internal",
  clientCap = MAX_PENDING_CLIENT_TASKS,
): Promise<boolean> {
  if (origin === "client" && room.pendingClient >= clientCap) {
    return Promise.resolve(false);
  }
  if (origin === "client") {
    room.pendingClient += 1;
  }
  room.pendingTotal += 1;
  const wrapped = () => {
    try {
      task();
    } finally {
      if (origin === "client") {
        room.pendingClient -= 1;
      }
      room.pendingTotal -= 1;
    }
  };
  const run = room.queue.then(wrapped, wrapped);
  room.queue = run.then(
    () => undefined,
    () => undefined,
  );
  return run.then(() => true);
}

function appendLog(room: Room, line: string): void {
  room.log.push(line);
  if (room.log.length > MAX_LOG_LINES) {
    room.log.splice(0, room.log.length - MAX_LOG_LINES);
  }
}

function rememberProcessed(room: Room, key: string, result: Processed): void {
  room.processed.set(key, result);
  while (room.processed.size > MAX_PROCESSED_COMMANDS) {
    const oldest = room.processed.keys().next().value;
    if (oldest === undefined) {
      break;
    }
    room.processed.delete(oldest);
  }
}

function bumpPhase(room: Room, timeoutMs: number): void {
  room.phaseVersion += 1;
  if (timeoutMs > 0 && room.game && room.game.phase.kind !== "gameOver") {
    room.windowDeadlineMs = Date.now() + timeoutMs;
  } else {
    room.windowDeadlineMs = null;
  }
}

function refillBucket(
  bucket: TokenBucket,
  capacity: number,
  refillPerSec: number,
  now: number,
): void {
  const elapsedSec = Math.max(0, now - bucket.updatedAt) / 1000;
  bucket.tokens = Math.min(capacity, bucket.tokens + elapsedSec * refillPerSec);
  bucket.updatedAt = now;
}

function takeToken(
  bucket: TokenBucket,
  capacity: number,
  refillPerSec: number,
): boolean {
  const now = Date.now();
  refillBucket(bucket, capacity, refillPerSec, now);
  if (bucket.tokens < 1) {
    return false;
  }
  bucket.tokens -= 1;
  return true;
}

function roomView(room: Room): RoomView {
  return {
    code: room.code,
    hostId: room.hostId,
    started: room.started,
    seats: room.seats.map((seat) => ({
      id: seat.id,
      name: seat.name,
      connected: seat.connected,
      bot: seat.bot,
    })),
    game: room.game,
    log: room.log,
  };
}

function send(socket: WebSocket, payload: unknown): void {
  if (socket.readyState === socket.OPEN) {
    socket.send(JSON.stringify(payload));
  }
}

function readBody(req: IncomingMessage): Promise<string> {
  return new Promise((resolve, reject) => {
    const chunks: Buffer[] = [];
    req.on("data", (chunk: Buffer) => {
      chunks.push(chunk);
      if (chunks.reduce((sum, part) => sum + part.length, 0) > HTTP_BODY_MAX_BYTES) {
        reject(new Error("body too large"));
      }
    });
    req.on("end", () => resolve(Buffer.concat(chunks).toString("utf8")));
    req.on("error", reject);
  });
}

function json(res: ServerResponse, status: number, body: unknown): void {
  const raw = JSON.stringify(body);
  res.writeHead(status, {
    "content-type": "application/json; charset=utf-8",
    "cache-control": "no-store",
  });
  res.end(raw);
}

function contentType(path: string): string {
  switch (extname(path)) {
    case ".html":
      return "text/html; charset=utf-8";
    case ".js":
      return "text/javascript; charset=utf-8";
    case ".css":
      return "text/css; charset=utf-8";
    default:
      return "application/octet-stream";
  }
}

async function serveStatic(urlPath: string, res: ServerResponse): Promise<void> {
  const relative = urlPath === "/" ? "/index.html" : urlPath;
  const resolved = normalize(join(PUBLIC_DIR, relative));
  if (!resolved.startsWith(PUBLIC_DIR)) {
    res.writeHead(403);
    res.end("forbidden");
    return;
  }
  try {
    const data = await readFile(resolved);
    res.writeHead(200, { "content-type": contentType(resolved) });
    res.end(data);
  } catch {
    if (urlPath.startsWith("/r/")) {
      const data = await readFile(join(PUBLIC_DIR, "index.html"));
      res.writeHead(200, { "content-type": "text/html; charset=utf-8" });
      res.end(data);
      return;
    }
    res.writeHead(404);
    res.end("not found");
  }
}

function occupant(
  room: Room,
  occupantId: string,
): { role: Role; connected: boolean; name: string } | null {
  const seat = room.seats.find((entry) => entry.id === occupantId);
  if (seat) {
    return { role: "player", connected: seat.connected, name: seat.name };
  }
  const spectator = room.spectators.find((entry) => entry.id === occupantId);
  if (spectator) {
    return {
      role: "spectator",
      connected: spectator.connected,
      name: spectator.name,
    };
  }
  return null;
}

function setConnected(room: Room, occupantId: string, connected: boolean): void {
  const seat = room.seats.find((entry) => entry.id === occupantId);
  if (seat) {
    seat.connected = connected;
    return;
  }
  const spectator = room.spectators.find((entry) => entry.id === occupantId);
  if (spectator) {
    spectator.connected = connected;
  }
}

function asCommand(command: Command | { kind: string }): Command {
  return command as Command;
}

export function startServer(
  port = PORT,
  host = HOST,
  options: ServerOptions = {},
): Promise<{ port: number; close: () => Promise<void> }> {
  const rooms = new Map<string, Room>();
  const sessions = new Map<string, Session>();
  const sockets = new Map<string, WebSocket>();
  const seedBase = options.seed ?? DEFAULT_SEED;
  const responseTimeoutMs = options.responseTimeoutMs ?? DEFAULT_TIMEOUT_MS;
  const botDelayMs = options.botDelayMs ?? DEFAULT_BOT_DELAY;
  const maxMatchMs =
    options.maxMatchMs ??
    (responseTimeoutMs > 0 ? MATCH_CLOCK_WINDOWS * responseTimeoutMs : 0);
  const rateBucketCapacity = options.rateBucketCapacity ?? RATE_BUCKET_CAPACITY;
  const rateRefillPerSec = options.rateRefillPerSec ?? RATE_REFILL_PER_SEC;
  const maxPendingClientTasks =
    options.maxPendingClientTasks ?? MAX_PENDING_CLIENT_TASKS;

  function newRoomCode(): string {
    const alphabet = "ABCDEFGHJKLMNPQRSTUVWXYZ";
    for (let attempt = 0; attempt < 50; attempt += 1) {
      let code = "";
      const bytes = randomBytes(4);
      for (let i = 0; i < 4; i += 1) {
        const value = bytes[i] ?? 0;
        code += alphabet[value % alphabet.length];
      }
      if (!rooms.has(code)) {
        return code;
      }
    }
    throw new Error("unable to allocate room code");
  }

  function clearTimers(room: Room): void {
    if (room.botTimer) {
      clearTimeout(room.botTimer);
      room.botTimer = null;
    }
    if (room.responseTimer) {
      clearTimeout(room.responseTimer);
      room.responseTimer = null;
    }
    if (room.matchTimer) {
      clearTimeout(room.matchTimer);
      room.matchTimer = null;
    }
  }

  function forceFinishMatch(room: Room): void {
    let steps = 0;
    while (room.game && room.game.phase.kind !== "gameOver" && steps < 2_000) {
      const waiting = [
        ...new Set(legalMoves(room.game).map((move) => move.playerId)),
      ];
      if (waiting.length === 0) {
        break;
      }
      for (const playerId of waiting) {
        const current = room.game;
        if (!current || current.phase.kind === "gameOver") {
          break;
        }
        const command = timeoutCommand(current, playerId);
        if (!command) {
          continue;
        }
        applySeatCommand(room, playerId, command);
        steps += 1;
      }
    }
    appendLog(room, "Match clock expired; remaining decisions were auto-played.");
  }

  function scheduleMatchClock(room: Room): void {
    if (room.matchTimer) {
      clearTimeout(room.matchTimer);
      room.matchTimer = null;
    }
    if (
      !room.game ||
      room.game.phase.kind === "gameOver" ||
      maxMatchMs <= 0 ||
      room.matchDeadlineMs === null
    ) {
      return;
    }
    const delay = Math.max(0, room.matchDeadlineMs - Date.now());
    room.matchTimer = setTimeout(() => {
      void enqueue(room, () => {
        room.matchTimer = null;
        if (!room.game || room.game.phase.kind === "gameOver") {
          return;
        }
        if (room.matchDeadlineMs !== null && Date.now() + 5 < room.matchDeadlineMs) {
          scheduleMatchClock(room);
          return;
        }
        forceFinishMatch(room);
        broadcast(room);
      });
    }, delay);
  }

  function broadcast(room: Room): void {
    const view = roomView(room);
    for (const seat of room.seats) {
      if (seat.bot) {
        continue;
      }
      const socket = sockets.get(seat.id);
      if (!socket) {
        continue;
      }
      const snapshot = buildSnapshot(view, seat.id, "player");
      const frame = { type: "snapshot", snapshot };
      if (room.game) {
        assertNoHiddenLeak(frame, room.game, seat.id);
      }
      send(socket, frame);
    }
    for (const spectator of room.spectators) {
      const socket = sockets.get(spectator.id);
      if (!socket) {
        continue;
      }
      const snapshot = buildSnapshot(view, spectator.id, "spectator");
      const frame = { type: "snapshot", snapshot };
      if (room.game) {
        assertNoHiddenLeak(frame, room.game, null);
      }
      send(socket, frame);
    }
    scheduleBots(room);
    scheduleTimeout(room);
    scheduleMatchClock(room);
  }

  function transferHost(room: Room): void {
    const hostSeat = room.seats.find((seat) => seat.id === room.hostId);
    if (hostSeat?.connected && !hostSeat.bot) {
      return;
    }
    const next = room.seats.find((seat) => seat.connected && !seat.bot);
    if (next && next.id !== room.hostId) {
      room.hostId = next.id;
      appendLog(room, `${next.name} is now host.`);
    }
  }

  function applySeatCommand(room: Room, playerId: string, command: Command): Processed {
    if (!room.game || !room.rng) {
      return { ok: false, code: "wrong_phase", message: "Game has not started" };
    }
    if (!isPlayerId(playerId)) {
      return { ok: false, code: "unknown_player", message: "Unknown player" };
    }
    const prev = room.game;
    const result = apply(prev, playerId, command, room.rng);
    if (!result.ok) {
      return { ok: false, code: result.error.code, message: result.error.message };
    }
    room.game = result.state;
    for (const line of narrateCommand(namesOf(room), playerId, command, prev, result.state)) {
      appendLog(room, line);
    }
    bumpPhase(room, responseTimeoutMs);
    return { ok: true };
  }

  function scheduleBots(room: Room): void {
    if (room.botTimer) {
      clearTimeout(room.botTimer);
      room.botTimer = null;
    }
    if (!room.game || room.game.phase.kind === "gameOver") {
      return;
    }
    const botMove = legalMoves(room.game).find((move) =>
      room.seats.some((seat) => seat.id === move.playerId && seat.bot),
    );
    if (!botMove) {
      return;
    }
    const scheduledVersion = room.phaseVersion;
    room.botTimer = setTimeout(() => {
      void enqueue(room, () => {
        if (room.phaseVersion !== scheduledVersion) {
          return;
        }
        room.botTimer = null;
        if (!room.game || room.game.phase.kind === "gameOver") {
          return;
        }
        const nextBot = legalMoves(room.game).find((move) =>
          room.seats.some((seat) => seat.id === move.playerId && seat.bot),
        );
        if (!nextBot) {
          return;
        }
        const seed = (room.seed + room.log.length * 997) >>> 0;
        const command = chooseBotCommand(room.game, nextBot.playerId, seed);
        if (!command) {
          return;
        }
        applySeatCommand(room, nextBot.playerId, command);
        broadcast(room);
      });
    }, botDelayMs);
  }

  function scheduleTimeout(room: Room): void {
    if (room.responseTimer) {
      clearTimeout(room.responseTimer);
      room.responseTimer = null;
    }
    if (!room.game || room.game.phase.kind === "gameOver" || responseTimeoutMs <= 0) {
      return;
    }
    const humanWaiting = legalMoves(room.game).some((move) =>
      room.seats.some((seat) => seat.id === move.playerId && !seat.bot),
    );
    if (!humanWaiting) {
      return;
    }
    if (room.windowDeadlineMs === null) {
      room.windowDeadlineMs = Date.now() + responseTimeoutMs;
    }
    const delay = Math.max(0, room.windowDeadlineMs - Date.now());
    const scheduledVersion = room.phaseVersion;
    room.responseTimer = setTimeout(() => {
      void enqueue(room, () => {
        if (room.phaseVersion !== scheduledVersion) {
          return;
        }
        room.responseTimer = null;
        if (!room.game || room.game.phase.kind === "gameOver") {
          return;
        }
        const waiting = [
          ...new Set(
            legalMoves(room.game)
              .map((move) => move.playerId)
              .filter((playerId) =>
                room.seats.some((seat) => seat.id === playerId && !seat.bot),
              ),
          ),
        ];
        for (const playerId of waiting) {
          if (!room.game) {
            break;
          }
          const command = timeoutCommand(room.game, playerId);
          if (!command) {
            continue;
          }
          const seat = room.seats.find((entry) => entry.id === playerId);
          const result = applySeatCommand(room, playerId, command);
          if (result.ok && seat) {
            appendLog(room, `${seat.name} stalled and was auto-played.`);
          }
        }
        broadcast(room);
      });
    }, delay);
  }

  function startMatch(room: Room, seed: number): void {
    room.seed = seed;
    room.rng = createRng(seed);
    room.game = createGame({
      playerIds: room.seats.map((seat) => seat.id),
      rng: room.rng,
    });
    room.started = true;
    room.processed.clear();
    room.phaseVersion = 0;
    room.windowDeadlineMs = null;
    room.matchDeadlineMs = maxMatchMs > 0 ? Date.now() + maxMatchMs : null;
    bumpPhase(room, responseTimeoutMs);
    const first = room.seats.find((seat) => seat.id === room.game?.actor);
    room.log = [`Game started. ${first?.name ?? "A player"} acts first.`];
  }

  function createRoom(name: string): {
    roomCode: string;
    playerId: string;
    sessionToken: string;
    joinPath: string;
  } {
    const code = newRoomCode();
    const playerId = newId("pl");
    const token = newToken();
    const room: Room = {
      code,
      hostId: playerId,
      seats: [{ id: playerId, name, token, connected: false, bot: false }],
      spectators: [],
      game: null,
      rng: null,
      seed: 0,
      started: false,
      log: [],
      processed: new Map(),
      queue: Promise.resolve(),
      pendingClient: 0,
      pendingTotal: 0,
      phaseVersion: 0,
      windowDeadlineMs: null,
      matchDeadlineMs: null,
      botTimer: null,
      responseTimer: null,
      matchTimer: null,
    };
    rooms.set(code, room);
    sessions.set(token, {
      token,
      roomCode: code,
      occupantId: playerId,
      role: "player",
    });
    return {
      roomCode: code,
      playerId,
      sessionToken: token,
      joinPath: `/r/${code}`,
    };
  }

  function joinRoom(
    code: string,
    name: string,
    role: Role,
  ):
    | {
        roomCode: string;
        playerId: string;
        sessionToken: string;
        joinPath: string;
        role: Role;
      }
    | { error: string; status: number } {
    const room = rooms.get(code);
    if (!room) {
      return { error: "room not found", status: 404 };
    }
    if (role === "player") {
      if (room.started) {
        return { error: "game already started; join as spectator", status: 409 };
      }
      if (room.seats.length >= MAX_SEATS) {
        return { error: "room is full", status: 409 };
      }
      const playerId = newId("pl");
      const token = newToken();
      room.seats.push({ id: playerId, name, token, connected: false, bot: false });
      sessions.set(token, {
        token,
        roomCode: code,
        occupantId: playerId,
        role: "player",
      });
      return {
        roomCode: code,
        playerId,
        sessionToken: token,
        joinPath: `/r/${code}`,
        role: "player",
      };
    }
    if (room.spectators.length >= MAX_SPECTATORS) {
      return { error: "spectator list is full", status: 409 };
    }
    const spectatorId = newId("sp");
    const token = newToken();
    room.spectators.push({
      id: spectatorId,
      name,
      token,
      connected: false,
    });
    sessions.set(token, {
      token,
      roomCode: code,
      occupantId: spectatorId,
      role: "spectator",
    });
    return {
      roomCode: code,
      playerId: spectatorId,
      sessionToken: token,
      joinPath: `/r/${code}`,
      role: "spectator",
    };
  }

  async function handleHttp(req: IncomingMessage, res: ServerResponse): Promise<void> {
    const url = new URL(req.url ?? "/", `http://${req.headers.host ?? "localhost"}`);
    if (req.method === "GET" && url.pathname === "/api/health") {
      json(res, 200, { ok: true });
      return;
    }
    if (req.method === "GET" && url.pathname === "/favicon.ico") {
      res.writeHead(204);
      res.end();
      return;
    }
    if (req.method === "POST" && url.pathname === "/api/rooms") {
      try {
        const body = CreateRoomSchema.parse(parseJson(await readBody(req)));
        json(res, 201, createRoom(body.name));
      } catch (error) {
        json(res, 400, { error: error instanceof Error ? error.message : "bad request" });
      }
      return;
    }
    const joinMatch = url.pathname.match(/^\/api\/rooms\/([A-Za-z]{4})\/(join|spectate)$/);
    if (req.method === "POST" && joinMatch) {
      const codeParsed = RoomCodeSchema.safeParse(joinMatch[1]);
      if (!codeParsed.success) {
        json(res, 400, { error: "invalid room code" });
        return;
      }
      try {
        const body = JoinRoomSchema.parse(parseJson(await readBody(req)));
        const role: Role = joinMatch[2] === "spectate" ? "spectator" : "player";
        const result = joinRoom(codeParsed.data, body.name, role);
        if ("error" in result) {
          json(res, result.status, { error: result.error });
          return;
        }
        const room = rooms.get(codeParsed.data);
        if (room) {
          await enqueue(room, () => broadcast(room));
        }
        json(res, 201, result);
      } catch (error) {
        json(res, 400, { error: error instanceof Error ? error.message : "bad request" });
      }
      return;
    }
    if (req.method === "GET") {
      await serveStatic(url.pathname, res);
      return;
    }
    json(res, 405, { error: "method not allowed" });
  }

  function enqueueClient(room: Room, socket: WebSocket, task: () => void): void {
    void enqueue(room, task, "client", maxPendingClientTasks).then((accepted) => {
      if (!accepted) {
        send(socket, {
          type: "error",
          code: "queue_full",
          message: "Room command queue is full",
        });
      }
    });
  }

  function handleSocketMessage(
    socket: WebSocket,
    raw: string,
    bound: { session: Session | null; bucket: TokenBucket },
  ): void {
    if (!takeToken(bound.bucket, rateBucketCapacity, rateRefillPerSec)) {
      send(socket, {
        type: "error",
        code: "rate_limited",
        message: "Too many messages",
      });
      return;
    }
    let parsed: unknown;
    try {
      parsed = parseJson(raw);
    } catch {
      send(socket, { type: "error", code: "malformed", message: "Malformed JSON" });
      return;
    }
    const message = ClientMessageSchema.safeParse(parsed);
    if (!message.success) {
      send(socket, {
        type: "error",
        code: "malformed",
        message: "Malformed payload",
      });
      return;
    }
    if (message.data.type === "hello") {
      const session = sessions.get(message.data.sessionToken);
      if (!session) {
        send(socket, { type: "error", code: "unauthorized", message: "Unknown session" });
        return;
      }
      const room = rooms.get(session.roomCode);
      if (!room) {
        send(socket, { type: "error", code: "not_found", message: "Room gone" });
        return;
      }
      bound.session = session;
      void enqueue(room, () => {
        const previous = sockets.get(session.occupantId);
        if (previous && previous !== socket) {
          previous.close();
        }
        sockets.set(session.occupantId, socket);
        const who = occupant(room, session.occupantId);
        const wasConnected = who?.connected ?? false;
        setConnected(room, session.occupantId, true);
        if (room.game && who && !wasConnected) {
          appendLog(room, `${who.name} reconnected.`);
        }
        transferHost(room);
        send(socket, {
          type: "welcome",
          playerId: session.occupantId,
          roomCode: room.code,
          role: session.role,
          joinPath: `/r/${room.code}`,
        });
        broadcast(room);
      });
      return;
    }

    const session = bound.session;
    if (!session) {
      send(socket, { type: "error", code: "unauthorized", message: "Hello first" });
      return;
    }
    const room = rooms.get(session.roomCode);
    if (!room) {
      send(socket, { type: "error", code: "not_found", message: "Room gone" });
      return;
    }

    const data = message.data;
    enqueueClient(room, socket, () => {
      if (session.role !== "player") {
        send(socket, {
          type: "error",
          code: "forbidden",
          message: "Spectators cannot act",
        });
        return;
      }
      if (data.type === "addBot") {
        if (session.occupantId !== room.hostId) {
          send(socket, { type: "error", code: "forbidden", message: "Only the host can add a bot" });
          return;
        }
        if (room.started) {
          send(socket, { type: "error", code: "wrong_phase", message: "Cannot add a bot after start" });
          return;
        }
        if (room.seats.length >= MAX_SEATS) {
          send(socket, { type: "error", code: "illegal_action", message: "Room is full" });
          return;
        }
        const botCount = room.seats.filter((seat) => seat.bot).length + 1;
        let name = `Bot ${botCount}`;
        let n = botCount;
        while (room.seats.some((seat) => seat.name.toLowerCase() === name.toLowerCase())) {
          n += 1;
          name = `Bot ${n}`;
        }
        room.seats.push({
          id: newId("bot"),
          name,
          token: newToken(),
          connected: true,
          bot: true,
        });
        appendLog(room, `${name} joined.`);
        broadcast(room);
        return;
      }
      if (data.type === "removeBot") {
        if (session.occupantId !== room.hostId) {
          send(socket, { type: "error", code: "forbidden", message: "Only the host can remove a bot" });
          return;
        }
        if (room.started) {
          send(socket, { type: "error", code: "wrong_phase", message: "Cannot remove a bot after start" });
          return;
        }
        const index = room.seats.findIndex(
          (seat) => seat.id === data.botId && seat.bot,
        );
        if (index < 0) {
          send(socket, { type: "error", code: "not_found", message: "Bot not found" });
          return;
        }
        const [removed] = room.seats.splice(index, 1);
        if (removed) {
          appendLog(room, `${removed.name} left.`);
        }
        broadcast(room);
        return;
      }
      if (data.type === "start") {
        if (session.occupantId !== room.hostId) {
          send(socket, { type: "error", code: "forbidden", message: "Only the host can start" });
          return;
        }
        if (room.started) {
          send(socket, { type: "error", code: "wrong_phase", message: "Already started" });
          return;
        }
        if (room.seats.length < 2) {
          send(socket, { type: "error", code: "illegal_action", message: "Need at least 2 players" });
          return;
        }
        const seed = seedBase ?? randomBytes(4).readUInt32BE(0);
        startMatch(room, seed);
        broadcast(room);
        return;
      }
      if (data.type === "rematch") {
        if (session.occupantId !== room.hostId) {
          send(socket, { type: "error", code: "forbidden", message: "Only the host can rematch" });
          return;
        }
        if (!room.game || room.game.phase.kind !== "gameOver") {
          send(socket, {
            type: "error",
            code: "wrong_phase",
            message: "Rematch only after a finished game",
          });
          return;
        }
        const seed = (seedBase ?? randomBytes(4).readUInt32BE(0)) + 1;
        startMatch(room, seed);
        broadcast(room);
        return;
      }
      if (data.type !== "command") {
        send(socket, { type: "error", code: "malformed", message: "Unknown message" });
        return;
      }
      if (!room.game) {
        send(socket, { type: "error", code: "wrong_phase", message: "Game has not started" });
        return;
      }
      const claimedId = data.playerId;
      if (claimedId && claimedId !== session.occupantId) {
        send(socket, {
          type: "error",
          code: "spoofed_player",
          message: "playerId does not match session",
        });
        return;
      }
      const key = `${session.occupantId}:${data.commandId}`;
      const prior = room.processed.get(key);
      if (prior) {
        if (!prior.ok) {
          send(socket, {
            type: "error",
            code: prior.code ?? "illegal_action",
            message: prior.message ?? "Command rejected",
          });
        }
        const snapshot = buildSnapshot(roomView(room), session.occupantId, "player");
        send(socket, { type: "snapshot", snapshot });
        return;
      }
      const result = applySeatCommand(
        room,
        session.occupantId,
        asCommand(data.command),
      );
      rememberProcessed(room, key, result);
      if (!result.ok) {
        send(socket, {
          type: "error",
          code: result.code ?? "illegal_action",
          message: result.message ?? "Command rejected",
        });
        return;
      }
      broadcast(room);
    });
  }

  const server = createServer((req, res) => {
    void handleHttp(req, res).catch(() => {
      json(res, 500, { error: "server error" });
    });
  });
  const wss = new WebSocketServer({ server, path: "/ws" });
  wss.on("connection", (socket) => {
    const bound: { session: Session | null; bucket: TokenBucket } = {
      session: null,
      bucket: { tokens: rateBucketCapacity, updatedAt: Date.now() },
    };
    socket.on("message", (data) => {
      const raw = typeof data === "string" ? data : data.toString("utf8");
      handleSocketMessage(socket, raw, bound);
    });
    socket.on("close", () => {
      const session = bound.session;
      if (!session) {
        return;
      }
      const room = rooms.get(session.roomCode);
      if (!room) {
        return;
      }
      void enqueue(room, () => {
        if (sockets.get(session.occupantId) === socket) {
          sockets.delete(session.occupantId);
          setConnected(room, session.occupantId, false);
          const who = occupant(room, session.occupantId);
          if (who) {
            appendLog(room, `${who.name} disconnected.`);
          }
          transferHost(room);
          broadcast(room);
        }
      });
    });
  });

  return new Promise((resolve, reject) => {
    server.listen(port, host, () => {
      const address = server.address();
      const boundPort = typeof address === "object" && address ? address.port : port;
      resolve({
        port: boundPort,
        close: () =>
          new Promise((closeResolve, closeReject) => {
            for (const room of rooms.values()) {
              clearTimers(room);
            }
            for (const client of wss.clients) {
              client.terminate();
            }
            wss.close();
            server.close((error) => {
              if (error) {
                closeReject(error);
                return;
              }
              closeResolve();
            });
          }),
      });
    });
    server.on("error", reject);
  });
}

const isDirect = process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1];
if (isDirect) {
  const started = await startServer();
  console.log(`Coup server listening on http://${HOST}:${started.port}`);
}
