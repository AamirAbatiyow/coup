import { afterEach, describe, expect, it } from "vitest";
import WebSocket from "ws";
import { createCoupServer } from "../src/server/index.js";
import type { PlayerView } from "../src/domain/view.js";
import type { ServerMessage } from "../src/server/protocol.js";

type Client = {
  ws: WebSocket;
  playerId: string;
  token: string;
  code: string;
  view: PlayerView;
  errors: string[];
};

const servers: Array<ReturnType<typeof createCoupServer>> = [];

afterEach(async () => {
  while (servers.length > 0) {
    const server = servers.pop();
    await server?.close();
  }
});

async function boot() {
  const app = createCoupServer(0);
  servers.push(app);
  const port = await app.listen();
  return { app, port };
}

function connect(port: number): Promise<WebSocket> {
  return new Promise((resolve, reject) => {
    const ws = new WebSocket(`ws://127.0.0.1:${port}/ws`);
    ws.once("open", () => resolve(ws));
    ws.once("error", reject);
  });
}

function waitFor(
  ws: WebSocket,
  predicate: (message: ServerMessage) => boolean,
  timeoutMs = 4000,
): Promise<ServerMessage> {
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => {
      ws.off("message", onMessage);
      reject(new Error("Timed out waiting for server message"));
    }, timeoutMs);
    function onMessage(data: WebSocket.RawData) {
      const message = JSON.parse(String(data)) as ServerMessage;
      if (predicate(message)) {
        clearTimeout(timer);
        ws.off("message", onMessage);
        resolve(message);
      }
    }
    ws.on("message", onMessage);
  });
}

async function createRoom(port: number, name: string): Promise<Client> {
  const ws = await connect(port);
  const pending = waitFor(ws, (message) => message.type === "joined");
  ws.send(JSON.stringify({ type: "create", name }));
  const joined = await pending;
  if (joined.type !== "joined") {
    throw new Error("expected joined");
  }
  const client: Client = {
    ws,
    playerId: joined.playerId,
    token: joined.token,
    code: joined.code,
    view: joined.view,
    errors: [],
  };
  attach(client);
  return client;
}

async function joinRoom(
  port: number,
  code: string,
  name: string,
  token?: string,
): Promise<Client> {
  const ws = await connect(port);
  const pending = waitFor(ws, (message) => message.type === "joined");
  ws.send(JSON.stringify({ type: "join", code, name, token }));
  const joined = await pending;
  if (joined.type !== "joined") {
    throw new Error("expected joined");
  }
  const client: Client = {
    ws,
    playerId: joined.playerId,
    token: joined.token,
    code: joined.code,
    view: joined.view,
    errors: [],
  };
  attach(client);
  return client;
}

function attach(client: Client): void {
  client.ws.on("message", (data) => {
    const message = JSON.parse(String(data)) as ServerMessage;
    if (message.type === "view" || message.type === "joined") {
      client.view = message.view;
    }
    if (message.type === "error") {
      client.errors.push(`${message.code}: ${message.message}`);
    }
  });
}

function sendCommand(client: Client, command: object, commandId: string = crypto.randomUUID()) {
  client.ws.send(JSON.stringify({ type: "command", commandId, command }));
}

async function waitUntil(
  predicate: () => boolean,
  timeoutMs = 4000,
): Promise<void> {
  const start = Date.now();
  while (!predicate()) {
    if (Date.now() - start > timeoutMs) {
      throw new Error("Timed out waiting for condition");
    }
    await new Promise((resolve) => setTimeout(resolve, 15));
  }
}

function leakFree(view: PlayerView): void {
  const json = JSON.stringify(view);
  expect(json.includes('"deck"')).toBe(false);
  for (const player of view.players) {
    if (player.id === view.you?.id) {
      continue;
    }
    for (const influence of player.influences) {
      if (!influence.revealed) {
        expect(influence.character).toBeNull();
      }
    }
  }
}

async function playUntilOver(clients: Client[], timeoutMs = 15000): Promise<void> {
  const start = Date.now();
  while (!clients.every((client) => client.view.status === "finished")) {
    if (Date.now() - start > timeoutMs) {
      throw new Error(
        `Game did not finish. phases=${clients.map((c) => c.view.phase.type).join(",")}`,
      );
    }
    for (const client of clients) {
      leakFree(client.view);
      act(client);
    }
    await new Promise((resolve) => setTimeout(resolve, 10));
  }
}

function act(client: Client): void {
  const view = client.view;
  const prompt = view.prompt.type;
  if (prompt === "start_game") {
    sendCommand(client, { type: "start_game" });
    return;
  }
  if (prompt === "declare_action") {
    const kind = view.legal.actions.includes("coup") && (view.you?.coins ?? 0) >= 7
      ? view.legal.actions.includes("coup") && ((view.you?.coins ?? 0) >= 10 || (view.you?.coins ?? 0) >= 7)
        ? "coup"
        : "income"
      : "income";
    if (kind === "coup") {
      const targetId = view.legal.targets[0];
      sendCommand(client, {
        type: "declare_action",
        action: { kind: "coup", targetId },
      });
      return;
    }
    sendCommand(client, { type: "declare_action", action: { kind: "income" } });
    return;
  }
  if (prompt === "challenge_or_pass" && view.legal.canPass) {
    sendCommand(client, { type: "pass" });
    return;
  }
  if ((prompt === "block_or_pass" || prompt === "pass_only") && view.legal.canPass) {
    sendCommand(client, { type: "pass" });
    return;
  }
  if (prompt === "reveal_influence") {
    const cardId = view.legal.revealCardIds[0];
    if (cardId) {
      sendCommand(client, { type: "reveal_influence", cardId });
    }
    return;
  }
  if (prompt === "complete_exchange") {
    const keep = view.prompt.keepCount;
    const returnCardIds = view.legal.exchangePool.slice(keep).map((card) => card.id);
    sendCommand(client, { type: "complete_exchange", returnCardIds });
  }
}

describe("websocket e2e", () => {
  it("creates a room, shares a code, and starts a 2-player game", async () => {
    const { port } = await boot();
    const host = await createRoom(port, "Aamir");
    const guest = await joinRoom(port, host.code, "Sam");
    await waitUntil(() => host.view.players.length === 2);
    expect(host.code).toHaveLength(6);
    expect(guest.view.you?.name).toBe("Sam");
    sendCommand(host, { type: "start_game" });
    await waitUntil(() => host.view.status === "playing" && guest.view.status === "playing");
    leakFree(host.view);
    leakFree(guest.view);
    expect(host.view.you?.cards).toHaveLength(2);
    expect(guest.view.players.find((player) => player.id === host.playerId)?.influences.every((influence) => influence.character === null || influence.revealed)).toBe(true);
  });

  it("plays a full multi-client game, reconnects, and rematches", async () => {
    const { port } = await boot();
    const a = await createRoom(port, "Aamir");
    const b = await joinRoom(port, a.code, "Sam");
    const c = await joinRoom(port, a.code, "Lee");
    await waitUntil(() => a.view.players.length === 3);
    sendCommand(a, { type: "start_game" });
    await waitUntil(() => a.view.status === "playing");

    b.ws.close();
    await waitUntil(() => a.view.players.find((player) => player.id === b.playerId)?.connected === false);
    const b2 = await joinRoom(port, a.code, "Sam", b.token);
    expect(b2.playerId).toBe(b.playerId);
    await waitUntil(() => a.view.players.find((player) => player.id === b.playerId)?.connected === true);

    await playUntilOver([a, b2, c]);
    expect(a.view.status).toBe("finished");
    expect(a.view.phase.type).toBe("game_over");

    sendCommand(a, { type: "rematch" });
    await waitUntil(() => a.view.status === "playing" && a.view.turnNumber === 1);
    expect(a.view.you?.cards.every((card) => !card.revealed)).toBe(true);
  });

  it("treats duplicate command ids as idempotent", async () => {
    const { port } = await boot();
    const a = await createRoom(port, "Aamir");
    const b = await joinRoom(port, a.code, "Sam");
    await waitUntil(() => a.view.players.length === 2 && a.view.prompt.type === "start_game");
    sendCommand(a, { type: "start_game" });
    await waitUntil(() => a.view.status === "playing");
    const actor = a.view.phase.type === "awaiting_action" && a.view.phase.actorId === a.playerId ? a : b;
    const commandId = "same-command";
    sendCommand(actor, { type: "declare_action", action: { kind: "income" } }, commandId);
    await waitUntil(() => (actor.view.you?.coins ?? 0) >= 2);
    const coins = actor.view.you?.coins;
    sendCommand(actor, { type: "declare_action", action: { kind: "income" } }, commandId);
    await new Promise((resolve) => setTimeout(resolve, 80));
    expect(actor.view.you?.coins).toBe(coins);
  });

  it("resolves simultaneous challenges deterministically", async () => {
    const { port } = await boot();
    const a = await createRoom(port, "Aamir");
    const b = await joinRoom(port, a.code, "Sam");
    const c = await joinRoom(port, a.code, "Lee");
    await waitUntil(() => a.view.players.length === 3 && a.view.prompt.type === "start_game");
    sendCommand(a, { type: "start_game" });
    await waitUntil(() => a.view.phase.type === "awaiting_action");
    const actor = [a, b, c].find((client) => client.view.prompt.type === "declare_action");
    if (!actor) {
      throw new Error("no actor");
    }
    sendCommand(actor, { type: "declare_action", action: { kind: "tax" } });
    await waitUntil(() => a.view.phase.type === "challenge_window");
    const challengers = [a, b, c].filter((client) => client.playerId !== actor.playerId);
    sendCommand(challengers[0]!, { type: "challenge" });
    sendCommand(challengers[1]!, { type: "challenge" });
    await waitUntil(
      () =>
        a.view.phase.type !== "challenge_window" ||
        challengers.some((client) => client.errors.length > 0),
    );
    const rejected = challengers.filter((client) =>
      client.errors.some((error) => error.startsWith("wrong_phase") || error.startsWith("not_eligible")),
    );
    expect(rejected.length).toBeGreaterThanOrEqual(1);
  });
});
