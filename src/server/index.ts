import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, join, normalize } from "node:path";
import { fileURLToPath } from "node:url";
import { WebSocketServer, type WebSocket } from "ws";
import {
  parseClientMessage,
  type ClientMessage,
  type ServerMessage,
} from "./protocol.js";
import { RoomManager, type Room } from "./rooms.js";

const PORT = Number(process.env.PORT ?? 3000);
const PUBLIC_DIR = fileURLToPath(new URL("../../public", import.meta.url));

const MIME: Record<string, string> = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".txt": "text/plain; charset=utf-8",
  ".json": "application/json; charset=utf-8",
};

type Client = {
  socket: WebSocket;
  room: Room | null;
  playerId: string | null;
};

function send(socket: WebSocket, message: ServerMessage): void {
  if (socket.readyState === socket.OPEN) {
    socket.send(JSON.stringify(message));
  }
}

async function serveStatic(urlPath: string): Promise<{
  status: number;
  body: Buffer | string;
  type: string;
}> {
  const clean = urlPath === "/" ? "/index.html" : (urlPath.split("?")[0] ?? "/index.html");
  const resolved = normalize(join(PUBLIC_DIR, clean));
  if (!resolved.startsWith(PUBLIC_DIR)) {
    return { status: 403, body: "Forbidden", type: "text/plain; charset=utf-8" };
  }
  try {
    const body = await readFile(resolved);
    return {
      status: 200,
      body,
      type: MIME[extname(resolved)] ?? "application/octet-stream",
    };
  } catch {
    if (clean !== "/index.html") {
      return serveStatic("/");
    }
    return { status: 404, body: "Not found", type: "text/plain; charset=utf-8" };
  }
}

export function createCoupServer(port = PORT) {
  const rooms = new RoomManager();
  const clients = new Set<Client>();

  function broadcast(room: Room): void {
    for (const client of clients) {
      if (client.room === room && client.playerId) {
        send(client.socket, { type: "view", view: room.viewFor(client.playerId) });
      }
    }
  }

  function fail(socket: WebSocket, code: string, message: string): void {
    send(socket, { type: "error", code, message });
  }

  function handleMessage(client: Client, message: ClientMessage): void {
    if (message.type === "ping") {
      send(client.socket, { type: "pong" });
      return;
    }

    if (message.type === "create") {
      const room = rooms.createRoom();
      const session = room.join(message.name);
      rooms.remember(session);
      client.room = room;
      client.playerId = session.playerId;
      send(client.socket, {
        type: "joined",
        token: session.token,
        playerId: session.playerId,
        code: session.code,
        view: room.viewFor(session.playerId),
      });
      broadcast(room);
      return;
    }

    if (message.type === "join") {
      const room = rooms.get(message.code);
      if (!room) {
        fail(client.socket, "unknown_room", "No room with that code.");
        return;
      }
      const session = room.join(message.name, message.token);
      rooms.remember(session);
      client.room = room;
      client.playerId = session.playerId;
      send(client.socket, {
        type: "joined",
        token: session.token,
        playerId: session.playerId,
        code: session.code,
        view: room.viewFor(session.playerId),
      });
      broadcast(room);
      return;
    }

    if (message.type === "reconnect") {
      const found = rooms.lookup(message.token);
      if (!found) {
        fail(client.socket, "unknown_session", "Session expired or unknown.");
        return;
      }
      const session = found.room.reconnect(message.token);
      client.room = found.room;
      client.playerId = session.playerId;
      send(client.socket, {
        type: "joined",
        token: session.token,
        playerId: session.playerId,
        code: session.code,
        view: found.room.viewFor(session.playerId),
      });
      broadcast(found.room);
      return;
    }

    if (message.type === "command") {
      if (!client.room || !client.playerId) {
        fail(client.socket, "not_joined", "Join a room first.");
        return;
      }
      const result = client.room.applyClientCommand(
        client.playerId,
        message.commandId,
        message.command,
      );
      if (result.error) {
        fail(client.socket, result.error.code, result.error.message);
      }
      broadcast(client.room);
    }
  }

  const server = createServer(async (req, res) => {
    const url = req.url ?? "/";
    if (url.startsWith("/health")) {
      res.writeHead(200, { "content-type": "application/json; charset=utf-8" });
      res.end(JSON.stringify({ ok: true, rooms: rooms.rooms.size }));
      return;
    }
    const file = await serveStatic(url);
    res.writeHead(file.status, { "content-type": file.type });
    res.end(file.body);
  });

  const wss = new WebSocketServer({ server, path: "/ws" });

  wss.on("connection", (socket) => {
    const client: Client = { socket, room: null, playerId: null };
    clients.add(client);

    socket.on("message", (data) => {
      const message = parseClientMessage(String(data));
      if (!message) {
        fail(socket, "invalid_message", "Could not parse message.");
        return;
      }
      try {
        handleMessage(client, message);
      } catch (error) {
        const err = error as { code?: string; message?: string };
        fail(socket, err.code ?? "server_error", err.message ?? "Server error.");
      }
    });

    socket.on("close", () => {
      clients.delete(client);
      if (client.room && client.playerId) {
        const stillHere = [...clients].some(
          (other) =>
            other.room === client.room && other.playerId === client.playerId,
        );
        if (!stillHere) {
          client.room.disconnect(client.playerId);
          broadcast(client.room);
        }
      }
    });
  });

  return {
    server,
    rooms,
    listen: () =>
      new Promise<number>((resolve) => {
        server.listen(port, "0.0.0.0", () => {
          const address = server.address();
          resolve(typeof address === "object" && address ? address.port : port);
        });
      }),
    close: () =>
      new Promise<void>((resolve, reject) => {
        for (const client of clients) {
          client.socket.close();
        }
        wss.close();
        server.close((error) => (error ? reject(error) : resolve()));
      }),
  };
}

const entry = process.argv[1] ?? "";
if (entry.endsWith("src/server/index.ts") || entry.endsWith("src/server/index.js")) {
  const app = createCoupServer();
  app.listen().then((port) => {
    console.log(`Coup listening on http://0.0.0.0:${port}`);
  });
}
