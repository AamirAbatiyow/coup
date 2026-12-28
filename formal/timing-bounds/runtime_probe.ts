import { startServer } from "../../src/server/index.ts";
import { DEFAULT_RESPONSE_TIMEOUT_MS } from "../../src/server/limits.ts";

function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

class Client {
  name: string;
  snapshot: { phaseKind?: string; actorId?: string | null; log?: string[] } | null = null;
  errors: Array<{ code?: string }> = [];
  playerId = "";
  sessionToken = "";
  roomCode = "";
  socket: WebSocket | null = null;

  constructor(name: string) {
    this.name = name;
  }

  async create(base: string): Promise<void> {
    const data = (await fetch(base + "/api/rooms", {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ name: this.name }),
    }).then((response) => response.json())) as Record<string, string>;
    this.playerId = String(data.playerId);
    this.sessionToken = String(data.sessionToken);
    this.roomCode = String(data.roomCode);
    await this.connect(base);
  }

  async join(base: string, code: string): Promise<void> {
    const data = (await fetch(base + `/api/rooms/${code}/join`, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ name: this.name }),
    }).then((response) => response.json())) as Record<string, string>;
    this.playerId = String(data.playerId);
    this.sessionToken = String(data.sessionToken);
    this.roomCode = String(data.roomCode);
    await this.connect(base);
  }

  async connect(base: string): Promise<void> {
    this.socket = new WebSocket(base.replace("http", "ws") + "/ws");
    await new Promise<void>((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error(`${this.name} websocket timeout`)), 4000);
      this.socket?.addEventListener("open", () => {
        this.socket?.send(JSON.stringify({ type: "hello", sessionToken: this.sessionToken }));
      });
      this.socket?.addEventListener("message", (event) => {
        const frame = JSON.parse(String(event.data)) as {
          type: string;
          snapshot?: { phaseKind?: string; actorId?: string | null; log?: string[] };
          code?: string;
        };
        if (frame.type === "error") {
          this.errors.push(frame);
        }
        if (frame.type === "snapshot" && frame.snapshot) {
          this.snapshot = frame.snapshot;
          clearTimeout(timer);
          resolve();
        }
      });
      this.socket?.addEventListener("error", () => {
        clearTimeout(timer);
        reject(new Error(`${this.name} websocket error`));
      });
    });
  }

  command(command: unknown): void {
    this.socket?.send(
      JSON.stringify({ type: "command", commandId: crypto.randomUUID(), command }),
    );
  }

  close(): void {
    this.socket?.close();
    this.socket = null;
  }
}

async function waitPhase(client: Client, phase: string): Promise<void> {
  const start = Date.now();
  while (client.snapshot?.phaseKind !== phase) {
    if (Date.now() - start > 4000) {
      throw new Error(`timeout waiting for ${phase}`);
    }
    await sleep(10);
  }
}

async function main(): Promise<void> {
  const timeoutMs = 220;
  const server = await startServer(0, "127.0.0.1", {
    responseTimeoutMs: timeoutMs,
    botDelayMs: 5,
    maxMatchMs: 20_000,
    rateBucketCapacity: 8,
    rateRefillPerSec: 1,
  });
  const base = `http://127.0.0.1:${server.port}`;
  const results: string[] = [];

  {
    const a = new Client("AfkA");
    const b = new Client("AfkB");
    await a.create(base);
    await b.join(base, a.roomCode);
    a.socket?.send(JSON.stringify({ type: "start" }));
    await waitPhase(a, "awaitAction");
    const opened = Date.now();
    await sleep(timeoutMs + 80);
    const stalled = (a.snapshot?.log ?? []).some((line) => line.includes("stalled"));
    if (!stalled) {
      throw new Error("AFK window did not auto-play");
    }
    if (Date.now() - opened > timeoutMs + 250) {
      throw new Error("AFK window exceeded timeout bound");
    }
    results.push("afk-window");
    a.close();
    b.close();
  }

  {
    const a = new Client("DiscA");
    const b = new Client("DiscB");
    await a.create(base);
    await b.join(base, a.roomCode);
    a.socket?.send(JSON.stringify({ type: "start" }));
    await waitPhase(a, "awaitAction");
    b.close();
    await sleep(timeoutMs + 80);
    const stalled = (a.snapshot?.log ?? []).some((line) => line.includes("stalled"));
    if (!stalled) {
      throw new Error("disconnected opponent froze the window");
    }
    results.push("disconnect-window");
    a.close();
  }

  {
    const a = new Client("RecA");
    const b = new Client("RecB");
    await a.create(base);
    await b.join(base, a.roomCode);
    a.socket?.send(JSON.stringify({ type: "start" }));
    await waitPhase(a, "awaitAction");
    await sleep(timeoutMs - 40);
    b.close();
    await sleep(15);
    await b.connect(base);
    await sleep(80);
    const stalled = (a.snapshot?.log ?? []).some((line) => line.includes("stalled"));
    if (!stalled) {
      throw new Error("reconnect extended the window deadline");
    }
    results.push("reconnect-grace");
    a.close();
    b.close();
  }

  {
    const a = new Client("RaceA");
    const b = new Client("RaceB");
    await a.create(base);
    await b.join(base, a.roomCode);
    a.socket?.send(JSON.stringify({ type: "start" }));
    await waitPhase(a, "awaitAction");
    const actor = a.snapshot?.actorId === a.playerId ? a : b;
    const started = Date.now();
    while (Date.now() - started < timeoutMs - 2) {
      /* spin to the deadline */
    }
    actor.command({ kind: "income" });
    await sleep(40);
    const log = a.snapshot?.log ?? [];
    const actorIncome = log.some((line) => line.includes(`${actor.name} takes Income`));
    const nextStalled = log.some(
      (line) => line.includes("stalled") && !line.startsWith(actor.name),
    );
    if (actorIncome && nextStalled) {
      throw new Error(`stale timeout applied after client action: ${log.join(" | ")}`);
    }
    if (!actorIncome && !log.some((line) => line.includes("stalled"))) {
      throw new Error(`neither action nor timeout resolved: ${log.join(" | ")}`);
    }
    results.push("timer-race");
    a.close();
    b.close();
  }

  {
    const a = new Client("FloodA");
    const b = new Client("FloodB");
    await a.create(base);
    await b.join(base, a.roomCode);
    a.socket?.send(JSON.stringify({ type: "start" }));
    await waitPhase(a, "awaitAction");
    for (let i = 0; i < 40; i += 1) {
      a.socket?.send(JSON.stringify({ type: "command", commandId: `flood-${i}-xxxx`, command: { kind: "income" } }));
    }
    await sleep(80);
    if (!a.errors.some((error) => error.code === "rate_limited")) {
      throw new Error("flood was not rate limited");
    }
    results.push("rate-limit");
    a.close();
    b.close();
  }

  await server.close();
  if (DEFAULT_RESPONSE_TIMEOUT_MS !== 90_000) {
    throw new Error("default timeout drifted from 90s");
  }
  console.log(`RUNTIME PROBE PASS ${results.join(",")}`);
}

await main();
