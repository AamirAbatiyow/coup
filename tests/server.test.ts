import { afterEach, describe, expect, it } from "vitest";
import { WebSocket } from "ws";
import { createCoupServer } from "../src/server/index.js";

type Inbox = {
  ws: WebSocket;
  messages: unknown[];
};

function waitFor(
  inbox: Inbox,
  predicate: (message: any) => boolean,
  timeoutMs = 4000,
): Promise<any> {
  const existing = inbox.messages.find(predicate);
  if (existing) return Promise.resolve(existing);
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => {
      reject(new Error(`Timed out waiting for message. Got: ${JSON.stringify(inbox.messages)}`));
    }, timeoutMs);
    const onMessage = (raw: WebSocket.RawData) => {
      const message = JSON.parse(String(raw));
      if (predicate(message)) {
        clearTimeout(timer);
        inbox.ws.off("message", onMessage);
        resolve(message);
      }
    };
    inbox.ws.on("message", onMessage);
  });
}

async function connect(port: number): Promise<Inbox> {
  const ws = new WebSocket(`ws://127.0.0.1:${port}/ws`);
  const inbox: Inbox = { ws, messages: [] };
  ws.on("message", (raw) => {
    inbox.messages.push(JSON.parse(String(raw)));
  });
  await new Promise<void>((resolve, reject) => {
    ws.once("open", () => resolve());
    ws.once("error", reject);
  });
  return inbox;
}

describe("websocket multiplayer server", () => {
  let close: (() => Promise<void>) | undefined;

  afterEach(async () => {
    if (close) await close();
    close = undefined;
  });

  it("creates a room, hides hidden cards, reconnects, and lets bots finish", async () => {
    const server = createCoupServer({ botDelayMs: 5, responseTimeoutMs: 30_000 });
    await new Promise<void>((resolve) => {
      server.httpServer.listen(0, "127.0.0.1", () => resolve());
    });
    const address = server.httpServer.address();
    if (!address || typeof address === "string") {
      throw new Error("No port");
    }
    const port = address.port;
    close = async () => {
      for (const client of server.wss.clients) {
        client.terminate();
      }
      server.wss.close();
      server.httpServer.closeAllConnections();
      await new Promise<void>((resolve, reject) => {
        server.httpServer.close((err) => (err ? reject(err) : resolve()));
      });
    };

    const host = await connect(port);
    host.ws.send(JSON.stringify({ type: "create", name: "Aamir" }));
    const welcome = await waitFor(host, (m) => m.type === "welcome");
    const lobby = await waitFor(host, (m) => m.type === "lobby");
    expect(lobby.lobby.room).toBe(welcome.room);
    expect(lobby.lobby.invitePath).toBe(`/?room=${welcome.room}`);

    const guest = await connect(port);
    guest.ws.send(
      JSON.stringify({ type: "join", room: welcome.room, name: "Bea" }),
    );
    const guestWelcome = await waitFor(guest, (m) => m.type === "welcome");
    expect(guestWelcome.playerId).not.toBe(welcome.playerId);

    host.ws.send(JSON.stringify({ type: "start" }));
    const hostState = await waitFor(host, (m) => m.type === "state");
    const guestState = await waitFor(guest, (m) => m.type === "state");

    const hostYou = hostState.game.players.find(
      (p: { id: string }) => p.id === hostState.game.youId,
    );
    const guestSeesHost = guestState.game.players.find(
      (p: { id: string }) => p.id === hostState.game.youId,
    );
    expect(hostYou.influence).toHaveLength(2);
    expect(guestSeesHost.influence).toBeUndefined();
    expect(guestSeesHost.faceDownCount).toBe(2);
    expect(guestSeesHost.influence).toBeUndefined();
    expect(hostState.game.seed).toBeNull();
    expect(
      guestState.game.players.find((p: { id: string }) => p.id === guestState.game.youId)
        .influence,
    ).toHaveLength(2);

    guest.ws.close();
    const reconnected = await connect(port);
    reconnected.ws.send(
      JSON.stringify({
        type: "reconnect",
        room: guestWelcome.room,
        token: guestWelcome.token,
      }),
    );
    const again = await waitFor(reconnected, (m) => m.type === "welcome");
    expect(again.playerId).toBe(guestWelcome.playerId);
    const restored = await waitFor(reconnected, (m) => m.type === "state");
    expect(
      restored.game.players.find((p: { id: string }) => p.id === again.playerId)
        .influence,
    ).toHaveLength(2);

    host.ws.close();
    reconnected.ws.close();
  });

  it("fills a solo lobby with a bot and plays over websocket", async () => {
    const server = createCoupServer({ botDelayMs: 1, responseTimeoutMs: 5_000 });
    await new Promise<void>((resolve) => {
      server.httpServer.listen(0, "127.0.0.1", () => resolve());
    });
    const address = server.httpServer.address();
    if (!address || typeof address === "string") {
      throw new Error("No port");
    }
    close = async () => {
      for (const client of server.wss.clients) {
        client.terminate();
      }
      server.wss.close();
      server.httpServer.closeAllConnections();
      await new Promise<void>((resolve, reject) => {
        server.httpServer.close((err) => (err ? reject(err) : resolve()));
      });
    };

    const host = await connect(address.port);
    host.ws.send(JSON.stringify({ type: "create", name: "Solo" }));
    await waitFor(host, (m) => m.type === "welcome");
    host.ws.send(JSON.stringify({ type: "addBot" }));
    await waitFor(
      host,
      (m) => m.type === "lobby" && m.lobby.seats.some((s: { bot: boolean }) => s.bot),
    );
    host.ws.send(JSON.stringify({ type: "start" }));

    const latestState = () =>
      [...host.messages].reverse().find((m: any) => m.type === "state") as any;

    await waitFor(host, (m) => m.type === "state");
    const started = Date.now();
    let lastEvents = -1;
    while (Date.now() - started < 25_000) {
      const stateMsg = latestState();
      if (!stateMsg) {
        await new Promise((r) => setTimeout(r, 20));
        continue;
      }
      if (stateMsg.game.phase.type === "GameOver") {
        break;
      }
      const legal = stateMsg.game.legal as Array<{
        type: string;
        action?: { type: string };
        claim?: string;
        cardIndex?: number;
        keepIndices?: number[];
      }>;
      if (legal.length > 0 && stateMsg.game.events.length !== lastEvents) {
        lastEvents = stateMsg.game.events.length;
        const choice =
          legal.find((c) => c.type === "DeclareAction" && c.action?.type === "Coup") ??
          legal.find((c) => c.type === "Pass") ??
          legal[0]!;
        let command: unknown;
        if (choice.type === "DeclareAction") {
          command = { type: "DeclareAction", action: choice.action };
        } else if (choice.type === "Challenge") {
          command = { type: "Challenge" };
        } else if (choice.type === "Pass") {
          command = { type: "Pass" };
        } else if (choice.type === "Block") {
          command = { type: "Block", claim: choice.claim };
        } else if (choice.type === "LoseInfluence") {
          command = { type: "LoseInfluence", cardIndex: choice.cardIndex };
        } else {
          command = { type: "Exchange", keepIndices: choice.keepIndices };
        }
        host.ws.send(JSON.stringify({ type: "command", command }));
      }
      await new Promise((r) => setTimeout(r, 15));
    }

    const stateMsg = latestState();

    expect(stateMsg.game.phase.type).toBe("GameOver");
    expect(stateMsg.game.seed).not.toBeNull();
    host.ws.close();
  });
});
