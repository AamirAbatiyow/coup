import { createReadStream, existsSync, statSync } from "node:fs";
import { createServer, type IncomingMessage, type ServerResponse } from "node:http";
import { extname, join, normalize } from "node:path";
import { fileURLToPath } from "node:url";
import { WebSocketServer, type WebSocket } from "ws";
import { parsePlayerId, type PlayerId } from "../game/ids.js";
import { parseClientMessage, type ServerMessage } from "../shared/protocol.js";
import { RoomStore } from "./rooms.js";

const MIME: Record<string, string> = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".svg": "image/svg+xml",
  ".json": "application/json; charset=utf-8",
};

type Client = {
  socket: WebSocket;
  code?: string;
  playerId?: PlayerId;
};

export function createCoupServer(options?: { port?: number; clientDir?: string }) {
  const store = new RoomStore();
  const clients = new Set<Client>();
  const clientDir =
    options?.clientDir ?? fileURLToPath(new URL("../../dist/client", import.meta.url));

  const server = createServer((req, res) => {
    serveHttp(req, res, clientDir);
  });
  const wss = new WebSocketServer({ server, path: "/ws" });

  wss.on("connection", (socket) => {
    const client: Client = { socket };
    clients.add(client);
    socket.on("message", (data) => {
      handleMessage(store, clients, client, data.toString());
    });
    socket.on("close", () => {
      clients.delete(client);
      if (client.code && client.playerId) {
        store.disconnect(client.code, client.playerId);
        broadcast(store, clients, client.code);
      }
    });
  });

  const port = options?.port ?? Number(process.env.PORT ?? 3000);
  return {
    store,
    server,
    listen(): Promise<number> {
      return new Promise((resolve) => {
        server.listen(port, "0.0.0.0", () => {
          const address = server.address();
          resolve(typeof address === "object" && address ? address.port : port);
        });
      });
    },
    close(): Promise<void> {
      return new Promise((resolve, reject) => {
        wss.close();
        server.close((error) => (error ? reject(error) : resolve()));
      });
    },
  };
}

function handleMessage(
  store: RoomStore,
  clients: Set<Client>,
  client: Client,
  raw: string,
): void {
  let parsed: unknown;
  try {
    parsed = JSON.parse(raw) as unknown;
  } catch {
    send(client.socket, { type: "error", error: "Invalid JSON" });
    return;
  }
  const message = parseClientMessage(parsed);
  if ("error" in message) {
    send(client.socket, { type: "error", error: message.error });
    return;
  }

  if (message.type === "create") {
    const created = store.create(message.name);
    bind(client, created.room.code, created.seat.id);
    send(client.socket, {
      type: "welcome",
      token: created.seat.token,
      playerId: created.seat.id,
      code: created.room.code,
    });
    broadcast(store, clients, created.room.code);
    return;
  }

  if (message.type === "join") {
    const joined = store.join(message.code, message.name, message.token);
    if (!joined.ok) {
      send(client.socket, { type: "error", error: joined.error });
      return;
    }
    bind(client, joined.room.code, joined.seat.id);
    send(client.socket, {
      type: "welcome",
      token: joined.seat.token,
      playerId: joined.seat.id,
      code: joined.room.code,
    });
    broadcast(store, clients, joined.room.code);
    return;
  }

  if (!client.code || !client.playerId) {
    send(client.socket, { type: "error", error: "Join a room first" });
    return;
  }

  if (message.type === "start") {
    const started = store.start(client.code, client.playerId);
    if (!started.ok) {
      send(client.socket, { type: "error", error: started.error });
      return;
    }
    broadcast(store, clients, client.code);
    return;
  }

  if (message.type === "rematch") {
    const rematch = store.rematch(client.code, client.playerId);
    if (!rematch.ok) {
      send(client.socket, { type: "error", error: rematch.error });
      return;
    }
    broadcast(store, clients, client.code);
    return;
  }

  const result = store.command(client.code, client.playerId, message.command);
  if (!result.ok) {
    send(client.socket, { type: "error", error: result.error });
    return;
  }
  broadcast(store, clients, client.code);
}

function bind(client: Client, code: string, playerId: PlayerId): void {
  client.code = code;
  client.playerId = parsePlayerId(playerId);
}

function broadcast(store: RoomStore, clients: Set<Client>, code: string): void {
  const room = store.get(code);
  if (!room) {
    return;
  }
  for (const client of clients) {
    if (client.code !== code || !client.playerId) {
      continue;
    }
    send(client.socket, { type: "state", view: store.viewFor(room, client.playerId) });
  }
}

function send(socket: WebSocket, message: ServerMessage): void {
  if (socket.readyState === socket.OPEN) {
    socket.send(JSON.stringify(message));
  }
}

function serveHttp(req: IncomingMessage, res: ServerResponse, clientDir: string): void {
  const url = req.url ?? "/";
  if (url === "/health") {
    res.writeHead(200, { "content-type": "text/plain; charset=utf-8" });
    res.end("ok");
    return;
  }
  if (!existsSync(clientDir)) {
    res.writeHead(200, { "content-type": "text/plain; charset=utf-8" });
    res.end("Coup server is running. Build the client or use npm run dev.");
    return;
  }
  const requested = url.split("?")[0] ?? "/";
  const relative = requested === "/" || requested.startsWith("/r/") ? "/index.html" : requested;
  const safe = normalize(relative).replace(/^(\.\.(\/|\\|$))+/, "");
  const filePath = join(clientDir, safe);
  if (!filePath.startsWith(clientDir) || !existsSync(filePath) || !statSync(filePath).isFile()) {
    const indexPath = join(clientDir, "index.html");
    if (existsSync(indexPath)) {
      res.writeHead(200, { "content-type": "text/html; charset=utf-8" });
      createReadStream(indexPath).pipe(res);
      return;
    }
    res.writeHead(404);
    res.end("Not found");
    return;
  }
  res.writeHead(200, { "content-type": MIME[extname(filePath)] ?? "application/octet-stream" });
  createReadStream(filePath).pipe(res);
}

const isDirectRun = process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1];
if (isDirectRun) {
  const app = createCoupServer();
  void app.listen().then((port) => {
    process.stdout.write(`Coup listening on ${port}\n`);
  });
}
