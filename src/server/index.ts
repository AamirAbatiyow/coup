import { createServer, type IncomingMessage, type ServerResponse } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, join, normalize } from "node:path";
import { fileURLToPath } from "node:url";
import { WebSocketServer, type WebSocket } from "ws";
import { parseClientMessage, type ServerMessage } from "./protocol.js";
import { RoomError, RoomManager, type Room, type Seat } from "./rooms.js";

const PORT = Number(process.env.PORT ?? 3000);
const PUBLIC_DIR = fileURLToPath(new URL("../../public", import.meta.url));

const MIME: Record<string, string> = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".svg": "image/svg+xml",
  ".jpg": "image/jpeg",
  ".jpeg": "image/jpeg",
  ".png": "image/png",
  ".webp": "image/webp",
  ".woff2": "font/woff2",
  ".txt": "text/plain; charset=utf-8",
  ".json": "application/json; charset=utf-8",
};

type Client = {
  ws: WebSocket;
  roomCode: string | null;
  playerId: string | null;
};

export function createCoupServer(options?: {
  botDelayMs?: number;
  responseTimeoutMs?: number;
}) {
  const rooms = new RoomManager(options);
  const clients = new Set<Client>();

  const httpServer = createServer(async (req, res) => {
    try {
      await handleHttp(req, res);
    } catch (error) {
      res.statusCode = 500;
      res.end("Server error");
      console.error(error);
    }
  });

  const wss = new WebSocketServer({ server: httpServer, path: "/ws" });

  function send(ws: WebSocket, message: ServerMessage): void {
    if (ws.readyState === ws.OPEN) {
      ws.send(JSON.stringify(message));
    }
  }

  function broadcastRoom(room: Room): void {
    for (const client of clients) {
      if (client.roomCode !== room.code || !client.playerId) {
        continue;
      }
      const lobby = rooms.lobbyView(room, client.playerId);
      const game = rooms.projectFor(room, client.playerId);
      if (game) {
        send(client.ws, { type: "state", game, lobby });
      } else {
        send(client.ws, { type: "lobby", lobby });
      }
    }
    rooms.scheduleBots(room, () => broadcastRoom(room));
    rooms.scheduleResponseTimeout(room, () => broadcastRoom(room));
  }

  function attach(client: Client, room: Room, seat: Seat): void {
    client.roomCode = room.code;
    client.playerId = seat.id;
    send(client.ws, {
      type: "welcome",
      room: room.code,
      playerId: seat.id,
      token: seat.token,
      name: seat.name,
    });
    broadcastRoom(room);
  }

  wss.on("connection", (ws) => {
    const client: Client = { ws, roomCode: null, playerId: null };
    clients.add(client);

    ws.on("message", (raw) => {
      try {
        const message = parseClientMessage(String(raw));
        handleClientMessage(client, message);
      } catch (error) {
        const text =
          error instanceof RoomError || error instanceof Error
            ? error.message
            : "Invalid message";
        send(ws, { type: "error", message: text });
      }
    });

    ws.on("close", () => {
      clients.delete(client);
      if (client.roomCode && client.playerId) {
        try {
          const room = rooms.getRoom(client.roomCode);
          rooms.markDisconnected(room, client.playerId);
          if (rooms.rooms.has(room.code)) {
            broadcastRoom(room);
          }
        } catch {
          // Room already gone.
        }
      }
    });
  });

  function handleClientMessage(
    client: Client,
    message: ReturnType<typeof parseClientMessage>,
  ): void {
    switch (message.type) {
      case "create": {
        if (client.roomCode) {
          throw new RoomError("Already in a room");
        }
        const { room, seat } = rooms.createRoom(message.name);
        attach(client, room, seat);
        return;
      }
      case "join": {
        if (client.roomCode) {
          throw new RoomError("Already in a room");
        }
        const { room, seat } = rooms.joinRoom(message.room, message.name);
        attach(client, room, seat);
        return;
      }
      case "reconnect": {
        const { room, seat } = rooms.reconnect(message.room, message.token);
        attach(client, room, seat);
        return;
      }
      case "addBot": {
        const { room, seat } = requireSeat(client);
        rooms.addBot(room, seat.id);
        broadcastRoom(room);
        return;
      }
      case "removeBot": {
        const { room, seat } = requireSeat(client);
        rooms.removeBot(room, seat.id, message.botId);
        broadcastRoom(room);
        return;
      }
      case "start": {
        const { room, seat } = requireSeat(client);
        rooms.startGame(room, seat.id);
        broadcastRoom(room);
        return;
      }
      case "command": {
        const { room, seat } = requireSeat(client);
        rooms.applyPlayerCommand(room, seat.id, message.command);
        broadcastRoom(room);
        return;
      }
      case "rematch": {
        const { room, seat } = requireSeat(client);
        rooms.rematch(room, seat.id);
        broadcastRoom(room);
        return;
      }
      case "leave": {
        if (client.roomCode && client.playerId) {
          try {
            const room = rooms.getRoom(client.roomCode);
            rooms.leave(room, client.playerId);
            if (rooms.rooms.has(room.code)) {
              broadcastRoom(room);
            }
          } catch {
            // Room already gone.
          }
        }
        client.roomCode = null;
        client.playerId = null;
        send(client.ws, { type: "left" });
        return;
      }
      default: {
        const _exhaustive: never = message;
        throw new RoomError(`Unknown message ${JSON.stringify(_exhaustive)}`);
      }
    }
  }

  function requireSeat(client: Client): { room: Room; seat: Seat } {
    if (!client.roomCode || !client.playerId) {
      throw new RoomError("Join a room first");
    }
    const room = rooms.getRoom(client.roomCode);
    const seat = room.seats.find((s) => s.id === client.playerId);
    if (!seat) {
      throw new RoomError("Seat not found");
    }
    return { room, seat };
  }

  return { httpServer, rooms, wss };
}

async function handleHttp(
  req: IncomingMessage,
  res: ServerResponse,
): Promise<void> {
  const url = new URL(req.url ?? "/", "http://localhost");
  if (url.pathname === "/health") {
    res.setHeader("content-type", "application/json; charset=utf-8");
    res.end(JSON.stringify({ ok: true }));
    return;
  }

  let pathname = url.pathname === "/" ? "/index.html" : url.pathname;
  pathname = normalize(pathname).replace(/^(\.\.[/\\])+/, "");
  const filePath = join(PUBLIC_DIR, pathname);
  if (!filePath.startsWith(PUBLIC_DIR)) {
    res.statusCode = 403;
    res.end("Forbidden");
    return;
  }
  try {
    const body = await readFile(filePath);
    res.setHeader("content-type", MIME[extname(filePath)] ?? "application/octet-stream");
    res.end(body);
  } catch {
    const index = await readFile(join(PUBLIC_DIR, "index.html"));
    res.setHeader("content-type", "text/html; charset=utf-8");
    res.end(index);
  }
}

const entry = process.argv[1] ?? "";
const isDirectRun =
  entry.endsWith("/src/server/index.ts") || entry.endsWith("/src/server/index.js");

if (isDirectRun) {
  const { httpServer } = createCoupServer();
  httpServer.listen(PORT, "0.0.0.0", () => {
    console.log(`Coup listening on http://0.0.0.0:${PORT}`);
  });
}
