import { startServer } from "../src/server/index.ts";
import { findLeakedCardIds } from "../src/shared/snapshot.ts";

type Json = Record<string, unknown>;

type Card = { id: string; character: string };

type Snapshot = {
  roomCode: string;
  phase: string;
  hostId: string;
  you: {
    id: string;
    role: "player" | "spectator";
    cards: Card[];
    exchangePool: Card[] | null;
  } | null;
  players: Array<{
    id: string;
    name: string;
    coins: number;
    influence: number;
    revealed: Card[];
    alive: boolean;
    connected: boolean;
    host: boolean;
  }>;
  pending: {
    waitingOn: string[];
    action: string;
    claim: string | null;
  } | null;
  influenceLossPlayerId: string | null;
  exchangePlayerId: string | null;
  winnerId: string | null;
  legal: Array<Record<string, unknown>>;
  log: string[];
  started: boolean;
};

type Frame = { type: string; snapshot?: Snapshot; code?: string; message?: string; playerId?: string };

class Client {
  readonly name: string;
  readonly frames: Frame[] = [];
  playerId = "";
  sessionToken = "";
  roomCode = "";
  snapshot: Snapshot | null = null;
  snapshotSeq = 0;
  errors: Frame[] = [];
  private socket: WebSocket | null = null;

  constructor(name: string) {
    this.name = name;
  }

  async create(base: string): Promise<void> {
    const data = await post(base, "/api/rooms", { name: this.name });
    this.absorbJoin(data);
    await this.connect(base);
  }

  async join(base: string, roomCode: string): Promise<void> {
    const data = await post(base, `/api/rooms/${roomCode}/join`, { name: this.name });
    this.absorbJoin(data);
    await this.connect(base);
  }

  async spectate(base: string, roomCode: string): Promise<void> {
    const data = await post(base, `/api/rooms/${roomCode}/spectate`, { name: this.name });
    this.absorbJoin(data);
    await this.connect(base);
  }

  async reconnect(base: string): Promise<void> {
    await this.connect(base);
  }

  send(payload: unknown): void {
    this.socket?.send(JSON.stringify(payload));
  }

  command(command: unknown): void {
    this.send({ type: "command", command });
  }

  close(): void {
    this.socket?.close();
    this.socket = null;
  }

  async waitFor(predicate: () => boolean, label: string, timeoutMs = 4000): Promise<void> {
    const start = Date.now();
    while (!predicate()) {
      if (Date.now() - start > timeoutMs) {
        throw new Error(`${this.name} timed out waiting for ${label}; phase=${this.snapshot?.phase ?? "none"}`);
      }
      await sleep(15);
    }
  }

  private absorbJoin(data: Json): void {
    this.playerId = String(data.playerId ?? "");
    this.sessionToken = String(data.sessionToken ?? "");
    this.roomCode = String(data.roomCode ?? "");
  }

  private async connect(base: string): Promise<void> {
    const url = base.replace("http", "ws") + "/ws";
    const before = this.snapshotSeq;
    await new Promise<void>((resolve, reject) => {
      const socket = new WebSocket(url);
      this.socket = socket;
      const timer = setTimeout(() => reject(new Error(`${this.name} websocket timeout`)), 4000);
      socket.addEventListener("open", () => {
        socket.send(JSON.stringify({ type: "hello", sessionToken: this.sessionToken }));
      });
      socket.addEventListener("message", (event) => {
        const frame = JSON.parse(String(event.data)) as Frame;
        this.frames.push(frame);
        if (frame.type === "error") {
          this.errors.push(frame);
        }
        if (frame.type === "welcome" && frame.playerId) {
          this.playerId = frame.playerId;
        }
        if (frame.type === "snapshot" && frame.snapshot) {
          this.snapshot = frame.snapshot;
          this.snapshotSeq += 1;
          if (this.snapshotSeq > before) {
            clearTimeout(timer);
            resolve();
          }
        }
      });
      socket.addEventListener("error", () => {
        clearTimeout(timer);
        reject(new Error(`${this.name} websocket error`));
      });
    });
    await this.waitFor(() => this.snapshotSeq > before, "fresh snapshot");
  }
}

async function post(base: string, path: string, body: unknown): Promise<Json> {
  const response = await fetch(base + path, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify(body),
  });
  const data = (await response.json()) as Json;
  if (!response.ok) {
    throw new Error(`${path} failed: ${JSON.stringify(data)}`);
  }
  return data;
}

function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

function living(clients: Client[]): Client[] {
  return clients.filter((client) => {
    const me = client.snapshot?.players.find((player) => player.id === client.playerId);
    return me?.alive !== false;
  });
}

function actor(clients: Client[]): Client {
  const current = clients[0]?.snapshot?.players.find((player) =>
    clients[0]?.snapshot?.phase === "AwaitingAction"
      ? player.id === (clients.find((client) => client.snapshot?.legal.some((command) => command.type === "action"))?.playerId)
      : false,
  );
  void current;
  const found = clients.find((client) =>
    client.snapshot?.legal.some((command) => command.type === "action"),
  );
  if (!found) {
    throw new Error("no actor with legal actions");
  }
  return found;
}

function choose(client: Client, allowCoup = true): Record<string, unknown> | null {
  const legal = client.snapshot?.legal ?? [];
  if (legal.length === 0) {
    return null;
  }
  const lose = legal.find((command) => command.type === "lose_influence");
  if (lose) {
    return lose;
  }
  const exchange = legal.find((command) => command.type === "exchange");
  if (exchange) {
    const handIds = new Set((client.snapshot?.you?.cards ?? []).map((card) => card.id));
    const keepOwn = legal.find((command) => {
      if (command.type !== "exchange" || !Array.isArray(command.keepIds)) {
        return false;
      }
      return command.keepIds.every((id) => handIds.has(String(id)));
    });
    return keepOwn ?? exchange;
  }
  if (allowCoup) {
    const coup = legal.find((command) => command.type === "action" && command.action === "coup");
    if (coup) {
      return coup;
    }
  }
  const income = legal.find((command) => command.type === "action" && command.action === "income");
  if (income) {
    return income;
  }
  const pass = legal.find((command) => command.type === "pass");
  if (pass) {
    return pass;
  }
  return legal[0] ?? null;
}

async function playUntil(
  clients: Client[],
  predicate: (clients: Client[]) => boolean,
  label: string,
  limit = 400,
  allowCoup = true,
): Promise<void> {
  for (let step = 0; step < limit; step += 1) {
    if (predicate(clients)) {
      return;
    }
    let acted = false;
    for (const client of living(clients)) {
      const command = choose(client, allowCoup);
      if (!command) {
        continue;
      }
      const before = client.snapshotSeq;
      client.command(command);
      await client.waitFor(
        () => client.snapshotSeq !== before || predicate(clients),
        `${label} step ${step}`,
      );
      acted = true;
      break;
    }
    if (!acted) {
      await sleep(20);
    }
  }
  throw new Error(`did not reach ${label}`);
}

function hiddenIdsFromTable(clients: Client[], viewer: Client): string[] {
  const ids: string[] = [];
  for (const other of clients) {
    if (other.playerId === viewer.playerId) {
      continue;
    }
    for (const card of other.snapshot?.you?.cards ?? []) {
      ids.push(card.id);
    }
    for (const card of other.snapshot?.you?.exchangePool ?? []) {
      ids.push(card.id);
    }
  }
  if (viewer.snapshot?.you?.role !== "player") {
    for (const other of clients) {
      for (const card of other.snapshot?.you?.cards ?? []) {
        ids.push(card.id);
      }
    }
  }
  return [...new Set(ids)];
}

function assertWireClean(players: Client[], spectators: Client[] = []): void {
  for (const viewer of [...players, ...spectators]) {
    const hidden = hiddenIdsFromTable(players, viewer);
    for (const frame of viewer.frames) {
      const leaked = findLeakedCardIds(frame, hidden);
      if (leaked.length > 0) {
        throw new Error(`${viewer.name} received leaked cards ${leaked.join(",")}`);
      }
      const raw = JSON.stringify(frame);
      for (const other of [...players, ...spectators]) {
        if (other.sessionToken && other.playerId !== viewer.playerId && raw.includes(other.sessionToken)) {
          throw new Error(`${viewer.name} received another session token`);
        }
      }
    }
  }
}

async function table(base: string, count: number): Promise<Client[]> {
  const clients = Array.from({ length: count }, (_, index) => new Client(`P${index + 1}`));
  const host = clients[0];
  if (!host) {
    throw new Error("missing host");
  }
  await host.create(base);
  for (const client of clients.slice(1)) {
    await client.join(base, host.roomCode);
  }
  host.send({ type: "start" });
  await host.waitFor(() => host.snapshot?.phase === "AwaitingAction", "game start");
  for (const client of clients) {
    await client.waitFor(() => client.snapshot?.started === true, "started snapshot");
  }
  return clients;
}

async function testRace(base: string): Promise<string> {
  const clients = await table(base, 4);
  const first = actor(clients);
  const target = clients.find((client) => client.playerId !== first.playerId);
  if (!target) {
    throw new Error("missing steal target");
  }
  first.command({ type: "action", action: "steal", targetId: target.playerId });
  await first.waitFor(() => first.snapshot?.phase === "AwaitingResponse", "steal window");
  const others = clients.filter((client) => client.playerId !== first.playerId);
  const challenger = others.find((client) => client.playerId !== target.playerId);
  const passer = others.find(
    (client) => client.playerId !== target.playerId && client.playerId !== challenger?.playerId,
  );
  if (!challenger || !passer) {
    throw new Error("need 3 responders");
  }
  challenger.command({ type: "challenge", playerId: challenger.playerId });
  target.command({ type: "block", character: "captain", playerId: target.playerId });
  passer.command({ type: "pass", playerId: passer.playerId });
  await first.waitFor(
    () =>
      first.snapshot?.phase === "AwaitingInfluenceLoss" ||
      first.snapshot?.phase === "AwaitingAction" ||
      first.snapshot?.phase === "GameOver" ||
      (first.snapshot?.phase === "AwaitingResponse" && first.snapshot.pending?.action !== "steal"),
    "race resolution",
  );
  await sleep(80);
  const phase = first.snapshot?.phase;
  if (phase === "AwaitingResponse" && first.snapshot?.pending?.action === "steal") {
    const waiting = first.snapshot.pending.waitingOn;
    if (waiting.length > 0) {
      throw new Error("steal response window stayed open after the race");
    }
  }
  const challengeLogged = first.snapshot?.log.some((line) => line.includes("challenges")) ?? false;
  if (!challengeLogged) {
    throw new Error("simultaneous challenge was lost");
  }
  assertWireClean(clients);
  return `race resolved in phase ${phase}`;
}

async function testSpoof(base: string): Promise<string> {
  const clients = await table(base, 3);
  const [host, other] = clients;
  if (!host || !other) {
    throw new Error("missing clients");
  }
  other.command({ type: "action", action: "income", playerId: host.playerId });
  await other.waitFor(() => other.errors.some((error) => error.code === "spoofed_player"), "spoof reject");
  other.command({ type: "action", action: "income" });
  await other.waitFor(() => other.errors.some((error) => error.code === "not_your_turn"), "out of turn");
  other.send("{not json");
  await other.waitFor(() => other.errors.some((error) => error.code === "malformed"), "malformed");
  other.send({ type: "command", command: { type: "explode" } });
  await other.waitFor(
    () => other.errors.filter((error) => error.code === "malformed").length >= 2,
    "bad schema",
  );
  host.command({ type: "action", action: "coup", targetId: "nope" });
  await host.waitFor(() => host.errors.some((error) => error.code === "invalid_target" || error.code === "illegal_action"), "bad target");
  if (host.snapshot?.players.find((player) => player.id === host.playerId)?.coins !== 2 && host.snapshot?.players[0]?.coins !== 2) {
    // 3 player game starts at 2 coins; spoof/out-of-turn must not change state
  }
  const coins = host.snapshot?.players.find((player) => player.id === host.playerId)?.coins;
  if (coins !== 2) {
    throw new Error(`spoofing mutated coins to ${coins}`);
  }
  assertWireClean(clients);
  return "spoof, turn, schema, and target checks rejected";
}

async function testLeaksAndSpectator(base: string): Promise<string> {
  const clients = await table(base, 3);
  const spectator = new Client("Spy");
  await spectator.spectate(base, clients[0]!.roomCode);
  await playUntil(clients, (tableClients) => tableClients[0]?.snapshot?.phase === "GameOver", "leak game", 500);
  assertWireClean(clients, [spectator]);
  if ((spectator.snapshot?.you?.cards.length ?? 0) !== 0) {
    throw new Error("spectator snapshot included cards");
  }
  return `inspected ${clients.reduce((sum, client) => sum + client.frames.length, 0) + spectator.frames.length} frames`;
}

async function reachPhase(base: string, phase: string): Promise<Client[]> {
  const clients = await table(base, 3);
  if (phase === "AwaitingAction") {
    return clients;
  }
  if (phase === "AwaitingResponse") {
    actor(clients).command({ type: "action", action: "foreign_aid" });
    await clients[0]!.waitFor(() => clients[0]!.snapshot?.phase === "AwaitingResponse", phase);
    return clients;
  }
  if (phase === "AwaitingInfluenceLoss") {
    await playUntil(
      clients,
      (tableClients) =>
        tableClients.some((client) =>
          client.snapshot?.legal.some((command) => command.type === "action" && command.action === "coup"),
        ),
      "coup available",
      400,
      false,
    );
    const rich = clients.find((client) =>
      client.snapshot?.legal.some((command) => command.type === "action" && command.action === "coup"),
    );
    if (!rich) {
      throw new Error("no coup available");
    }
    const coup = rich.snapshot?.legal.find((command) => command.type === "action" && command.action === "coup");
    rich.command(coup);
    await clients[0]!.waitFor(() => clients[0]!.snapshot?.phase === "AwaitingInfluenceLoss", phase);
    return clients;
  }
  if (phase === "AwaitingExchange") {
    const current = actor(clients);
    current.command({ type: "action", action: "exchange" });
    await current.waitFor(
      () =>
        current.snapshot?.phase === "AwaitingExchange" ||
        current.snapshot?.phase === "AwaitingResponse",
      "exchange declared",
    );
    if (current.snapshot?.phase === "AwaitingResponse") {
      for (const client of clients) {
        if (client.snapshot?.legal.some((command) => command.type === "pass")) {
          client.command({ type: "pass" });
        }
      }
      await current.waitFor(
        () =>
          current.snapshot?.phase === "AwaitingExchange" ||
          current.snapshot?.phase === "AwaitingInfluenceLoss",
        phase,
      );
      const afterPass: string | undefined = current.snapshot?.phase;
      if (afterPass === "AwaitingInfluenceLoss") {
        await playUntil(
          clients,
          (tableClients) => tableClients[0]?.snapshot?.phase === "AwaitingExchange",
          phase,
        );
      }
    }
    return clients;
  }
  throw new Error(`unknown phase ${phase}`);
}

async function testReconnect(base: string, phase: string): Promise<string> {
  const clients = await reachPhase(base, phase);
  const focusedId =
    clients[0]?.snapshot?.influenceLossPlayerId ??
    clients[0]?.snapshot?.exchangePlayerId ??
    clients[0]?.playerId;
  const victim =
    clients.find((client) => client.playerId === focusedId) ??
    clients.find((client) => (client.snapshot?.you?.cards.length ?? 0) > 0) ??
    clients[0];
  if (!victim) {
    throw new Error("no victim");
  }
  const beforeCards = JSON.stringify(victim.snapshot?.you?.cards ?? []);
  const beforePhase = victim.snapshot?.phase;
  victim.close();
  const observer = clients.find((client) => client.playerId !== victim.playerId);
  if (!observer) {
    throw new Error("no observer");
  }
  await observer.waitFor(
    () => observer.snapshot?.players.find((player) => player.id === victim.playerId)?.connected === false,
    "disconnect visible",
  );
  await victim.reconnect(base);
  await victim.waitFor(() => victim.snapshot?.phase === beforePhase, "phase restored");
  const afterCards = JSON.stringify(victim.snapshot?.you?.cards ?? []);
  if (beforeCards !== afterCards) {
    throw new Error("reconnect changed private cards");
  }
  if (victim.snapshot?.you?.id !== victim.playerId) {
    throw new Error("reconnect lost seat");
  }
  assertWireClean(clients);
  return `${phase} restored for ${victim.name}`;
}

async function testHostTransfer(base: string): Promise<string> {
  const clients = await table(base, 3);
  const host = clients[0]!;
  host.close();
  await clients[1]!.waitFor(() => clients[1]!.snapshot?.hostId !== host.playerId, "host transfer");
  const newHostId = clients[1]!.snapshot?.hostId;
  if (!newHostId || newHostId === host.playerId) {
    throw new Error("host did not transfer");
  }
  return `host moved to ${newHostId}`;
}

async function testFullGame(base: string, count: number): Promise<string> {
  const clients = await table(base, count);
  await playUntil(clients, (tableClients) => tableClients[0]?.snapshot?.phase === "GameOver", `${count}p game`, 800);
  const winner = clients[0]?.snapshot?.winnerId;
  if (!winner) {
    throw new Error("missing winner");
  }
  assertWireClean(clients);
  const host = clients.find((client) => client.playerId === clients[0]?.snapshot?.hostId) ?? clients[0]!;
  host.send({ type: "rematch" });
  await host.waitFor(() => host.snapshot?.phase === "AwaitingAction" && host.snapshot.winnerId === null, "rematch");
  if (host.snapshot?.players.some((player) => player.influence !== 2)) {
    throw new Error("rematch did not redeal");
  }
  return `${count}p winner ${winner} then rematch`;
}

async function main(): Promise<void> {
  const server = await startServer(0, "127.0.0.1");
  const base = `http://127.0.0.1:${server.port}`;
  const results: Array<{ name: string; ok: boolean; detail: string }> = [];

  const cases: Array<[string, () => Promise<string>]> = [
    ["race", () => testRace(base)],
    ["spoof", () => testSpoof(base)],
    ["leaks", () => testLeaksAndSpectator(base)],
    ["reconnect-AwaitingAction", () => testReconnect(base, "AwaitingAction")],
    ["reconnect-AwaitingResponse", () => testReconnect(base, "AwaitingResponse")],
    ["reconnect-AwaitingInfluenceLoss", () => testReconnect(base, "AwaitingInfluenceLoss")],
    ["reconnect-AwaitingExchange", () => testReconnect(base, "AwaitingExchange")],
    ["host-transfer", () => testHostTransfer(base)],
    ["game-2", () => testFullGame(base, 2)],
    ["game-4", () => testFullGame(base, 4)],
    ["game-6", () => testFullGame(base, 6)],
  ];

  for (const [name, run] of cases) {
    try {
      const detail = await run();
      results.push({ name, ok: true, detail });
      console.log(`PASS  ${name}  ${detail}`);
    } catch (error) {
      const detail = error instanceof Error ? error.message : String(error);
      results.push({ name, ok: false, detail });
      console.log(`FAIL  ${name}  ${detail}`);
    }
  }

  await server.close();
  const failed = results.filter((result) => !result.ok);
  console.log("");
  console.log(failed.length === 0 ? "HARNESS PASS" : "HARNESS ISSUES");
  for (const result of results) {
    console.log(`${result.ok ? "PASS" : "FAIL"} ${result.name}: ${result.detail}`);
  }
  if (failed.length > 0) {
    process.exitCode = 1;
  }
}

await main();
