export type Json = Record<string, unknown>;

export type Card = { id: string; role: string };

export type Command = Record<string, unknown> & { kind?: string };

export type Snapshot = {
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
  legal: Command[];
  log: string[];
  turn: number;
  turnId: string | null;
  windowId: string | null;
};

export type Frame = {
  type: string;
  snapshot?: Snapshot;
  code?: string;
  message?: string;
  playerId?: string;
};

export function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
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

export class Client {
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

  command(
    command: unknown,
    commandId: string = crypto.randomUUID(),
    extra: { turnId?: string; windowId?: string; playerId?: string } = {},
  ): void {
    this.send({ type: "command", commandId, command, ...extra });
  }

  close(): void {
    this.socket?.close();
    this.socket = null;
  }

  async waitFor(predicate: () => boolean, label: string, timeoutMs = 8000): Promise<void> {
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

export async function table(base: string, count: number): Promise<Client[]> {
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

export function living(clients: Client[]): Client[] {
  return clients.filter((client) => {
    const me = client.snapshot?.players.find((player) => player.id === client.playerId);
    return me?.alive !== false;
  });
}

export function actor(clients: Client[]): Client {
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

export function choose(client: Client): Command | null {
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
    return returns[0] ?? null;
  }
  const coup = legal.find((command) => command.kind === "coup");
  if (coup) {
    return coup;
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

export async function playUntil(
  clients: Client[],
  predicate: (clients: Client[]) => boolean,
  label: string,
  limit = 900,
): Promise<void> {
  for (let step = 0; step < limit; step += 1) {
    if (predicate(clients)) {
      return;
    }
    let acted = false;
    for (const client of living(clients)) {
      const command = choose(client);
      if (!command) {
        continue;
      }
      const before = client.snapshotSeq;
      client.command(command);
      await client.waitFor(
        () => client.snapshotSeq !== before || client.errors.length > 0 || predicate(clients),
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

export function hiddenIdsFromTable(clients: Client[], viewer: Client): string[] {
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

export function assertWireClean(players: Client[], spectators: Client[] = []): void {
  for (const viewer of [...players, ...spectators]) {
    const hidden = hiddenIdsFromTable(players, viewer);
    for (const frame of viewer.frames) {
      const raw = JSON.stringify(frame);
      for (const id of hidden) {
        if (raw.includes(`"${id}"`)) {
          throw new Error(`${viewer.name} received leaked card ${id}`);
        }
      }
      for (const other of [...players, ...spectators]) {
        if (other.sessionToken && other.playerId !== viewer.playerId && raw.includes(other.sessionToken)) {
          throw new Error(`${viewer.name} received another session token`);
        }
      }
    }
  }
}
