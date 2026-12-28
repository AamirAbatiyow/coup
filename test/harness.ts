import { startServer } from "../src/server/index.ts";
import { findLeakedCardIds } from "../src/shared/snapshot.ts";

type Json = Record<string, unknown>;

type Card = { id: string; role: string };

type Command = Record<string, unknown> & { kind?: string };

type Snapshot = {
  roomCode: string;
  hostId: string;
  started: boolean;
  phaseKind: string;
  you: {
    id: string;
    role: "player" | "spectator";
    cards: Card[];
    exchangeDrawn: Card[] | null;
  } | null;
  players: Array<{
    id: string;
    name: string;
    coins: number;
    influenceCount: number;
    revealed: Card[];
    alive: boolean;
    connected: boolean;
    host: boolean;
    bot: boolean;
  }>;
  waitingOn: string[];
  influenceLossPlayerId: string | null;
  exchangePlayerId: string | null;
  proveClaimantId: string | null;
  winnerId: string | null;
  turn: number;
  windowId: number;
  legal: Command[];
  log: string[];
};

type Frame = {
  type: string;
  snapshot?: Snapshot;
  code?: string;
  message?: string;
  playerId?: string;
};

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

  command(command: unknown, commandId: string = crypto.randomUUID()): void {
    this.send({
      type: "command",
      commandId,
      command,
      windowId: this.snapshot?.windowId ?? 0,
      turnId: this.snapshot?.turn ?? 0,
    });
  }

  close(): void {
    this.socket?.close();
    this.socket = null;
  }

  async waitFor(predicate: () => boolean, label: string, timeoutMs = 6000): Promise<void> {
    const start = Date.now();
    while (!predicate()) {
      if (Date.now() - start > timeoutMs) {
        throw new Error(
          `${this.name} timed out waiting for ${label}; phase=${this.snapshot?.phaseKind ?? "none"}`,
        );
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
    const url = `${base.replace("http", "ws")}/ws`;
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

function phaseOf(client: Client | undefined): string | undefined {
  return client?.snapshot?.phaseKind;
}

function living(clients: Client[]): Client[] {
  return clients.filter((client) => {
    const me = client.snapshot?.players.find((player) => player.id === client.playerId);
    return me?.alive !== false;
  });
}

function actor(clients: Client[]): Client {
  const found = clients.find((client) =>
    client.snapshot?.legal.some((command) =>
      ["income", "foreignAid", "tax", "coup", "assassinate", "steal", "exchange"].includes(
        String(command.kind),
      ),
    ),
  );
  if (!found) {
    throw new Error("no actor with legal actions");
  }
  return found;
}

function choose(client: Client, allowCoup = true): Command | null {
  const legal = client.snapshot?.legal ?? [];
  if (legal.length === 0) {
    return null;
  }
  const reveal = legal.find((command) => command.kind === "reveal");
  if (reveal) {
    return reveal;
  }
  const prove = legal.find((command) => command.kind === "prove");
  if (prove) {
    return prove;
  }
  const concede = legal.find((command) => command.kind === "concede");
  if (concede) {
    return concede;
  }
  const returns = legal.filter((command) => command.kind === "returnCards");
  if (returns.length > 0) {
    const handIds = new Set((client.snapshot?.you?.cards ?? []).map((card) => card.id));
    const keepOwn = returns.find((command) => {
      const ids = command.cardIds;
      if (!Array.isArray(ids)) {
        return false;
      }
      return ids.every((id) => !handIds.has(String(id)));
    });
    return keepOwn ?? returns[0] ?? null;
  }
  if (allowCoup) {
    const coup = legal.find((command) => command.kind === "coup");
    if (coup) {
      return coup;
    }
  }
  const income = legal.find((command) => command.kind === "income");
  if (income) {
    return income;
  }
  const pass = legal.find((command) => command.kind === "pass");
  if (pass) {
    return pass;
  }
  return legal[0] ?? null;
}

async function playUntil(
  clients: Client[],
  predicate: (clients: Client[]) => boolean,
  label: string,
  limit = 500,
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
        () =>
          client.snapshotSeq !== before ||
          client.errors.length > 0 ||
          predicate(clients),
        `${label} step ${step}`,
      );
      acted = true;
      break;
    }
    if (!acted) {
      await sleep(25);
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
    for (const card of other.snapshot?.you?.exchangeDrawn ?? []) {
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
  await host.waitFor(() => host.snapshot?.phaseKind === "awaitAction", "game start");
  for (const client of clients) {
    await client.waitFor(() => client.snapshot?.started === true, "started snapshot");
  }
  return clients;
}

async function passPending(clients: Client[], phaseKind: string, label: string): Promise<void> {
  const host = clients[0];
  if (!host) {
    throw new Error("missing host");
  }
  for (let step = 0; step < 20; step += 1) {
    if (phaseOf(host) === phaseKind) {
      return;
    }
    let acted = false;
    for (const client of clients) {
      if (client.snapshot?.legal.some((command) => command.kind === "pass")) {
        const before = client.snapshotSeq;
        client.command({ kind: "pass" });
        await client.waitFor(
          () => client.snapshotSeq !== before || phaseOf(host) === phaseKind,
          `${label} pass`,
        );
        acted = true;
        break;
      }
    }
    if (!acted) {
      await sleep(20);
    }
  }
  throw new Error(`did not reach ${label}; phase=${phaseOf(host) ?? "none"}`);
}

async function testRace(base: string): Promise<string> {
  const clients = await table(base, 4);
  const first = actor(clients);
  const target = clients.find((client) => client.playerId !== first.playerId);
  if (!target) {
    throw new Error("missing steal target");
  }
  first.command({ kind: "steal", target: target.playerId });
  await first.waitFor(() => first.snapshot?.phaseKind === "awaitActionChallenge", "steal window");
  const others = clients.filter((client) => client.playerId !== first.playerId);
  const challenger = others.find((client) => client.playerId !== target.playerId);
  const passer = others.find(
    (client) => client.playerId !== target.playerId && client.playerId !== challenger?.playerId,
  );
  if (!challenger || !passer) {
    throw new Error("need 3 responders");
  }
  challenger.command({ kind: "challenge" }, "race-challenge-01");
  target.command({ kind: "block", role: "captain" });
  passer.command({ kind: "pass" });
  await first.waitFor(
    () =>
      first.snapshot?.phaseKind === "awaitProve" ||
      first.snapshot?.phaseKind === "awaitLoseInfluence" ||
      first.snapshot?.phaseKind === "awaitAction" ||
      first.snapshot?.phaseKind === "gameOver",
    "race resolution",
  );
  await sleep(80);
  const challengeLogged = first.snapshot?.log.some((line) => line.includes("challenges")) ?? false;
  if (!challengeLogged) {
    throw new Error("simultaneous challenge was lost");
  }
  assertWireClean(clients);
  return `race resolved in phase ${first.snapshot?.phaseKind}`;
}

async function testSpoof(base: string): Promise<string> {
  const clients = await table(base, 3);
  const [host, other] = clients;
  if (!host || !other) {
    throw new Error("missing clients");
  }
  other.command({ kind: "income" });
  other.send({
    type: "command",
    commandId: "spoof-command-1",
    command: { kind: "income" },
    windowId: other.snapshot?.windowId ?? 0,
    turnId: other.snapshot?.turn ?? 0,
    playerId: host.playerId,
  });
  await other.waitFor(() => other.errors.some((error) => error.code === "spoofed_player"), "spoof reject");
  await other.waitFor(
    () => other.errors.some((error) => error.code === "notActor" || error.code === "wrongPhase"),
    "out of turn",
  );
  other.send("{not json");
  await other.waitFor(() => other.errors.some((error) => error.code === "malformed"), "malformed");
  other.send({ type: "command", commandId: "bad-schema-1", command: { kind: "explode" } });
  await other.waitFor(
    () => other.errors.filter((error) => error.code === "malformed").length >= 2,
    "bad schema",
  );
  host.command({ kind: "coup", target: "nope" });
  await host.waitFor(
    () => host.errors.some((error) => error.code === "invalidTarget" || error.code === "illegal_action"),
    "bad target",
  );
  const coins = host.snapshot?.players.find((player) => player.id === host.playerId)?.coins;
  if (coins !== 2) {
    throw new Error(`spoofing mutated coins to ${coins}`);
  }
  assertWireClean(clients);
  return "spoof, turn, schema, and target checks rejected";
}

async function testIdempotency(base: string): Promise<string> {
  const clients = await table(base, 2);
  const host = actor(clients);
  const before = host.snapshot?.players.find((player) => player.id === host.playerId)?.coins ?? 0;
  host.command({ kind: "income" }, "idempotent-income");
  await host.waitFor(
    () => (host.snapshot?.players.find((player) => player.id === host.playerId)?.coins ?? 0) === before + 1,
    "first income",
  );
  host.command({ kind: "income" }, "idempotent-income");
  await sleep(80);
  const after = host.snapshot?.players.find((player) => player.id === host.playerId)?.coins;
  if (after !== before + 1) {
    throw new Error(`duplicate command changed coins to ${after}`);
  }
  return "duplicate command id ignored";
}

async function testLeaksAndSpectator(base: string): Promise<string> {
  const clients = await table(base, 3);
  const spectator = new Client("Spy");
  await spectator.spectate(base, clients[0]!.roomCode);
  await playUntil(clients, (tableClients) => tableClients[0]?.snapshot?.phaseKind === "gameOver", "leak game", 700);
  assertWireClean(clients, [spectator]);
  if ((spectator.snapshot?.you?.cards.length ?? 0) !== 0) {
    throw new Error("spectator snapshot included cards");
  }
  return `inspected ${clients.reduce((sum, client) => sum + client.frames.length, 0) + spectator.frames.length} frames`;
}

async function reachPhase(base: string, phase: string): Promise<Client[]> {
  const clients = await table(base, 3);
  if (phase === "awaitAction") {
    return clients;
  }
  const current = actor(clients);
  if (phase === "awaitActionChallenge") {
    current.command({ kind: "tax" });
    await current.waitFor(() => current.snapshot?.phaseKind === "awaitActionChallenge", phase);
    return clients;
  }
  if (phase === "awaitProve") {
    current.command({ kind: "tax" });
    await current.waitFor(() => current.snapshot?.phaseKind === "awaitActionChallenge", "tax challenge");
    const challenger = clients.find((client) => client.playerId !== current.playerId);
    if (!challenger) {
      throw new Error("missing challenger");
    }
    challenger.command({ kind: "challenge" });
    await current.waitFor(() => current.snapshot?.phaseKind === "awaitProve", phase);
    return clients;
  }
  if (phase === "awaitBlock") {
    current.command({ kind: "foreignAid" });
    await current.waitFor(() => current.snapshot?.phaseKind === "awaitBlock", phase);
    return clients;
  }
  if (phase === "awaitBlockChallenge") {
    current.command({ kind: "foreignAid" });
    await current.waitFor(() => current.snapshot?.phaseKind === "awaitBlock", "block window");
    await Promise.all(
      clients.map((client) =>
        client.waitFor(() => client.snapshot?.phaseKind === "awaitBlock", "block snapshot"),
      ),
    );
    const blocker = clients.find((client) =>
      client.snapshot?.legal.some((command) => command.kind === "block"),
    );
    if (!blocker) {
      throw new Error("missing blocker");
    }
    blocker.command({ kind: "block", role: "duke" });
    await current.waitFor(() => current.snapshot?.phaseKind === "awaitBlockChallenge", phase);
    return clients;
  }
  if (phase === "awaitLoseInfluence") {
    await playUntil(
      clients,
      (tableClients) =>
        tableClients.some((client) => client.snapshot?.legal.some((command) => command.kind === "coup")),
      "coup available",
      500,
      false,
    );
    const rich = clients.find((client) =>
      client.snapshot?.legal.some((command) => command.kind === "coup"),
    );
    if (!rich) {
      throw new Error("no coup available");
    }
    const coup = rich.snapshot?.legal.find((command) => command.kind === "coup");
    rich.command(coup);
    await clients[0]!.waitFor(() => clients[0]!.snapshot?.phaseKind === "awaitLoseInfluence", phase);
    return clients;
  }
  if (phase === "awaitExchange") {
    current.command({ kind: "exchange" });
    await current.waitFor(
      () =>
        current.snapshot?.phaseKind === "awaitExchange" ||
        current.snapshot?.phaseKind === "awaitActionChallenge",
      "exchange declared",
    );
    if (phaseOf(current) === "awaitActionChallenge") {
      await passPending(clients, "awaitExchange", phase);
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
    clients[0]?.snapshot?.proveClaimantId ??
    clients[0]?.playerId;
  const victim =
    clients.find((client) => client.playerId === focusedId) ??
    clients.find((client) => (client.snapshot?.you?.cards.length ?? 0) > 0) ??
    clients[0];
  if (!victim) {
    throw new Error("no victim");
  }
  const beforeCards = JSON.stringify(victim.snapshot?.you?.cards ?? []);
  const beforePhase = victim.snapshot?.phaseKind;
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
  await victim.waitFor(() => victim.snapshot?.phaseKind === beforePhase, "phase restored");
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
  await playUntil(
    clients,
    (tableClients) => tableClients[0]?.snapshot?.phaseKind === "gameOver",
    `${count}p game`,
    900,
  );
  const winner = clients[0]?.snapshot?.winnerId;
  if (!winner) {
    throw new Error("missing winner");
  }
  assertWireClean(clients);
  const host = clients.find((client) => client.playerId === clients[0]?.snapshot?.hostId) ?? clients[0]!;
  host.send({ type: "rematch" });
  await host.waitFor(
    () => host.snapshot?.phaseKind === "awaitAction" && host.snapshot.winnerId === null,
    "rematch",
  );
  if (host.snapshot?.players.some((player) => player.influenceCount !== 2)) {
    throw new Error("rematch did not redeal");
  }
  return `${count}p winner ${winner} then rematch`;
}

async function testBotGame(base: string): Promise<string> {
  const host = new Client("Solo");
  await host.create(base);
  host.send({ type: "addBot" });
  await host.waitFor(() => (host.snapshot?.players.length ?? 0) === 2, "bot seated");
  host.send({ type: "start" });
  await host.waitFor(() => host.snapshot?.phaseKind === "awaitAction", "bot game start");
  await playUntil([host], () => host.snapshot?.phaseKind === "gameOver", "bot game", 900);
  if (!host.snapshot?.winnerId) {
    throw new Error("bot game missing winner");
  }
  assertWireClean([host]);
  return `bot game winner ${host.snapshot.winnerId}`;
}

async function main(): Promise<void> {
  const server = await startServer(0, "127.0.0.1", {
    botDelayMs: 10,
    responseTimeoutMs: 120_000,
  });
  const base = `http://127.0.0.1:${server.port}`;
  const results: Array<{ name: string; ok: boolean; detail: string }> = [];

  const cases: Array<[string, () => Promise<string>]> = [
    ["race", () => testRace(base)],
    ["spoof", () => testSpoof(base)],
    ["idempotency", () => testIdempotency(base)],
    ["leaks", () => testLeaksAndSpectator(base)],
    ["reconnect-awaitAction", () => testReconnect(base, "awaitAction")],
    ["reconnect-awaitActionChallenge", () => testReconnect(base, "awaitActionChallenge")],
    ["reconnect-awaitProve", () => testReconnect(base, "awaitProve")],
    ["reconnect-awaitBlock", () => testReconnect(base, "awaitBlock")],
    ["reconnect-awaitBlockChallenge", () => testReconnect(base, "awaitBlockChallenge")],
    ["reconnect-awaitLoseInfluence", () => testReconnect(base, "awaitLoseInfluence")],
    ["reconnect-awaitExchange", () => testReconnect(base, "awaitExchange")],
    ["host-transfer", () => testHostTransfer(base)],
    ["bot-game", () => testBotGame(base)],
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
  process.exit(failed.length > 0 ? 1 : 0);
}

await main();
