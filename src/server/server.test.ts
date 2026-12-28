import { afterEach, describe, expect, it } from "vitest";
import WebSocket from "ws";
import type { ServerMessage } from "../shared/protocol.js";
import { createCoupServer } from "./index.js";

type Client = {
  socket: WebSocket;
  messages: ServerMessage[];
};

const servers: Array<ReturnType<typeof createCoupServer>> = [];

afterEach(async () => {
  while (servers.length > 0) {
    const server = servers.pop();
    await server?.close();
  }
});

describe("multiplayer server", () => {
  it("creates a room, joins, starts, plays income, hides hidden cards, and reconnects", async () => {
    const app = createCoupServer({ port: 0 });
    servers.push(app);
    const port = await app.listen();
    const host = await connect(port);
    host.socket.send(JSON.stringify({ type: "create", name: "Aamir" }));
    const hostWelcome = await waitFor(host, "welcome");
    const guest = await connect(port);
    guest.socket.send(
      JSON.stringify({ type: "join", code: hostWelcome.code, name: "Sam" }),
    );
    const guestWelcome = await waitFor(guest, "welcome");
    await waitFor(host, "state");
    host.socket.send(JSON.stringify({ type: "start" }));
    const hostPlay = await waitForKind(host, "play");
    const guestPlay = await waitForKind(guest, "play");
    expect(hostPlay.game.self.hand).toHaveLength(2);
    expect(guestPlay.game.self.hand).toHaveLength(2);
    expect(
      hostPlay.game.players
        .find((player) => player.id !== hostPlay.you)
        ?.cards.every((card) => card.visibility === "hidden"),
    ).toBe(true);
    const actor = hostPlay.game.actorId === hostPlay.you ? host : guest;
    actor.socket.send(JSON.stringify({ type: "command", command: { kind: "income" } }));
    const afterIncome = await waitForKind(
      actor,
      "play",
      (view) => view.game.log.some((event) => event.kind === "action"),
    );
    expect(afterIncome.game.log.some((event) => event.kind === "action")).toBe(true);

    guest.socket.close();
    const rejoined = await connect(port);
    rejoined.socket.send(
      JSON.stringify({
        type: "join",
        code: guestWelcome.code,
        name: "Sam",
        token: guestWelcome.token,
      }),
    );
    const restored = await waitForKind(rejoined, "play");
    expect(restored.you).toBe(guestWelcome.playerId);
    expect(restored.game.self.hand).toHaveLength(2);
    host.socket.close();
    rejoined.socket.close();
  });

  it("rejects a late challenge after the window closes", async () => {
    const app = createCoupServer({ port: 0 });
    servers.push(app);
    const port = await app.listen();
    const host = await connect(port);
    host.socket.send(JSON.stringify({ type: "create", name: "Aamir" }));
    const welcome = await waitFor(host, "welcome");
    const guest = await connect(port);
    guest.socket.send(JSON.stringify({ type: "join", code: welcome.code, name: "Sam" }));
    await waitFor(guest, "welcome");
    host.socket.send(JSON.stringify({ type: "start" }));
    const play = await waitForKind(host, "play");
    const actor = play.game.actorId === play.you ? host : guest;
    const other = actor === host ? guest : host;
    actor.socket.send(JSON.stringify({ type: "command", command: { kind: "tax" } }));
    await waitForKind(other, "play", (view) => view.game.phase.kind === "awaitingChallenge");
    other.socket.send(JSON.stringify({ type: "command", command: { kind: "pass" } }));
    await waitForKind(actor, "play", (view) => view.game.phase.kind === "awaitingAction");
    other.socket.send(JSON.stringify({ type: "command", command: { kind: "challenge" } }));
    const error = await waitFor(other, "error");
    expect(error.error.length).toBeGreaterThan(0);
    host.socket.close();
    guest.socket.close();
  });
});

async function connect(port: number): Promise<Client> {
  const socket = new WebSocket(`ws://127.0.0.1:${port}/ws`);
  const client: Client = { socket, messages: [] };
  socket.on("message", (data) => {
    client.messages.push(JSON.parse(String(data)) as ServerMessage);
  });
  await new Promise<void>((resolve, reject) => {
    socket.once("open", () => resolve());
    socket.once("error", reject);
  });
  return client;
}

async function waitFor<T extends ServerMessage["type"]>(
  client: Client,
  type: T,
): Promise<Extract<ServerMessage, { type: T }>> {
  const started = Date.now();
  while (Date.now() - started < 2000) {
    const found = [...client.messages].reverse().find((message) => message.type === type);
    if (found && found.type === type) {
      return found as Extract<ServerMessage, { type: T }>;
    }
    await delay(20);
  }
  throw new Error(`Timed out waiting for ${type}`);
}

async function waitForKind(
  client: Client,
  kind: "play",
  predicate?: (view: Extract<ServerMessage, { type: "state" }>["view"] & { kind: "play" }) => boolean,
): Promise<Extract<ServerMessage, { type: "state" }>["view"] & { kind: "play" }> {
  const started = Date.now();
  while (Date.now() - started < 2000) {
    const states = client.messages.filter((message) => message.type === "state");
    for (const message of [...states].reverse()) {
      if (message.type === "state" && message.view.kind === kind) {
        if (!predicate || predicate(message.view)) {
          return message.view;
        }
      }
    }
    await delay(20);
  }
  throw new Error(`Timed out waiting for ${kind}`);
}

function delay(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}
