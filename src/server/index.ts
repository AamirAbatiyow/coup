import { createServer, type IncomingMessage, type ServerResponse } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, join, normalize } from "node:path";
import { fileURLToPath } from "node:url";
import { WebSocketServer, type WebSocket } from "ws";
import { applyCommand, startGame } from "../shared/engine.ts";
import {
  ClientMessageSchema,
  CreateRoomSchema,
  JoinRoomSchema,
  parseJson,
  RoomCodeSchema,
  type ParsedGameCommand,
} from "../shared/protocol.ts";
import {
  assertNoHiddenLeak,
  buildSnapshot,
  type RoomView,
} from "../shared/snapshot.ts";
import type { GameCommand, GameState } from "../shared/types.ts";
import { randomBytes } from "node:crypto";

const ROOT = fileURLToPath(new URL("../..", import.meta.url));
const PUBLIC_DIR = join(ROOT, "public");
const PORT = Number(process.env.PORT ?? "3456");
const HOST = process.env.HOST ?? "127.0.0.1";
const DEFAULT_SEED = process.env.COUP_SEED
  ? Number(process.env.COUP_SEED)
  : undefined;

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
};

type Spectator = {
  id: string;
  name: string;
  token: string;
  connected: boolean;
};

type Room = {
  code: string;
  hostId: string;
  seats: Seat[];
  spectators: Spectator[];
  game: GameState | null;
  started: boolean;
  queue: Promise<void>;
};

const rooms = new Map<string, Room>();
const sessions = new Map<string, Session>();
const sockets = new Map<string, WebSocket>();

function newId(prefix: string): string {
  return `${prefix}_${randomBytes(8).toString("hex")}`;
}

function newToken(): string {
  return randomBytes(24).toString("hex");
}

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

function enqueue(room: Room, task: () => void): Promise<void> {
  const run = room.queue.then(task, task);
  room.queue = run.then(
    () => undefined,
    () => undefined,
  );
  return run;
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
    })),
    game: room.game,
  };
}

function send(socket: WebSocket, payload: unknown): void {
  if (socket.readyState === socket.OPEN) {
    socket.send(JSON.stringify(payload));
  }
}

function broadcast(room: Room): void {
  const view = roomView(room);
  for (const seat of room.seats) {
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
}

function transferHost(room: Room): void {
  const host = room.seats.find((seat) => seat.id === room.hostId);
  if (host?.connected) {
    return;
  }
  const next = room.seats.find((seat) => seat.connected);
  if (next) {
    room.hostId = next.id;
    if (room.game) {
      room.game.log.push(`${next.name} is now host.`);
    }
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

function readBody(req: IncomingMessage): Promise<string> {
  return new Promise((resolve, reject) => {
    const chunks: Buffer[] = [];
    req.on("data", (chunk: Buffer) => {
      chunks.push(chunk);
      if (chunks.reduce((sum, part) => sum + part.length, 0) > 16_384) {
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
    seats: [{ id: playerId, name, token, connected: false }],
    spectators: [],
    game: null,
    started: false,
    queue: Promise.resolve(),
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
    if (room.seats.length >= 6) {
      return { error: "room is full", status: 409 };
    }
    const playerId = newId("pl");
    const token = newToken();
    room.seats.push({ id: playerId, name, token, connected: false });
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

function toGameCommand(command: ParsedGameCommand): GameCommand {
  switch (command.type) {
    case "action":
      return command.targetId
        ? { type: "action", action: command.action, targetId: command.targetId }
        : { type: "action", action: command.action };
    case "block":
      return { type: "block", character: command.character };
    case "lose_influence":
      return { type: "lose_influence", cardId: command.cardId };
    case "exchange":
      return { type: "exchange", keepIds: command.keepIds };
    case "challenge":
      return { type: "challenge" };
    case "pass":
      return { type: "pass" };
  }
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

function handleSocketMessage(socket: WebSocket, raw: string, bound: { session: Session | null }): void {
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
      setConnected(room, session.occupantId, true);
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

  void enqueue(room, () => {
    if (session.role !== "player") {
      send(socket, {
        type: "error",
        code: "forbidden",
        message: "Spectators cannot act",
      });
      return;
    }
    if (message.data.type === "start") {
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
      const seed = DEFAULT_SEED ?? randomBytes(4).readUInt32BE(0);
      room.game = startGame(
        room.seats.map((seat) => ({ id: seat.id, name: seat.name })),
        seed,
      );
      room.started = true;
      broadcast(room);
      return;
    }
    if (message.data.type === "rematch") {
      if (session.occupantId !== room.hostId) {
        send(socket, { type: "error", code: "forbidden", message: "Only the host can rematch" });
        return;
      }
      if (!room.game || room.game.phase.kind !== "game_over") {
        send(socket, { type: "error", code: "wrong_phase", message: "Rematch only after a finished game" });
        return;
      }
      const seed = DEFAULT_SEED ?? randomBytes(4).readUInt32BE(0);
      room.game = startGame(
        room.seats.map((seat) => ({ id: seat.id, name: seat.name })),
        seed + 1,
      );
      room.started = true;
      broadcast(room);
      return;
    }
    if (message.data.type !== "command") {
      send(socket, { type: "error", code: "malformed", message: "Unknown message" });
      return;
    }
    if (!room.game) {
      send(socket, { type: "error", code: "wrong_phase", message: "Game has not started" });
      return;
    }
    const claimedId = message.data.command.playerId;
    if (claimedId && claimedId !== session.occupantId) {
      send(socket, {
        type: "error",
        code: "spoofed_player",
        message: "playerId does not match session",
      });
      return;
    }
    const result = applyCommand(
      room.game,
      session.occupantId,
      toGameCommand(message.data.command),
    );
    if (!result.ok) {
      send(socket, { type: "error", code: result.code, message: result.message });
      return;
    }
    room.game = result.state;
    broadcast(room);
  });
}

export function startServer(port = PORT, host = HOST): Promise<{ port: number; close: () => Promise<void> }> {
  const server = createServer((req, res) => {
    void handleHttp(req, res).catch(() => {
      json(res, 500, { error: "server error" });
    });
  });
  const wss = new WebSocketServer({ server, path: "/ws" });
  wss.on("connection", (socket) => {
    const bound: { session: Session | null } = { session: null };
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
          if (room.game && who) {
            room.game.log.push(`${who.name} disconnected.`);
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
