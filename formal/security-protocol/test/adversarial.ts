import { startServer } from "../../../src/server/index.ts";

type Json = Record<string, unknown>;

type Frame = {
  type: string;
  code?: string;
  message?: string;
  playerId?: string;
  roomCode?: string;
  role?: string;
  snapshot?: {
    roomCode: string;
    started: boolean;
    you: { id: string; role: string; cards: unknown[] } | null;
    players: Array<{ id: string; coins: number }>;
    phaseKind: string;
    log: string[];
  };
};

type Seat = {
  name: string;
  playerId: string;
  sessionToken: string;
  roomCode: string;
  role: string;
};

function sleep(ms: number): Promise<void> {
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

class SocketClient {
  readonly frames: Frame[] = [];
  readonly errors: Frame[] = [];
  welcome: Frame | null = null;
  snapshot: Frame["snapshot"] | null = null;
  private socket: WebSocket | null = null;

  async connect(base: string): Promise<void> {
    const url = `${base.replace("http", "ws")}/ws`;
    await new Promise<void>((resolve, reject) => {
      const socket = new WebSocket(url);
      this.socket = socket;
      const timer = setTimeout(() => reject(new Error("websocket open timeout")), 4000);
      socket.addEventListener("open", () => {
        clearTimeout(timer);
        resolve();
      });
      socket.addEventListener("message", (event) => {
        const frame = JSON.parse(String(event.data)) as Frame;
        this.frames.push(frame);
        if (frame.type === "error") {
          this.errors.push(frame);
        }
        if (frame.type === "welcome") {
          this.welcome = frame;
        }
        if (frame.type === "snapshot" && frame.snapshot) {
          this.snapshot = frame.snapshot;
        }
      });
      socket.addEventListener("error", () => {
        clearTimeout(timer);
        reject(new Error("websocket error"));
      });
    });
  }

  send(payload: unknown): void {
    this.socket?.send(JSON.stringify(payload));
  }

  sendRaw(payload: string): void {
    this.socket?.send(payload);
  }

  close(): void {
    this.socket?.close();
    this.socket = null;
  }

  async waitFor(predicate: () => boolean, label: string, timeoutMs = 4000): Promise<void> {
    const start = Date.now();
    while (!predicate()) {
      if (Date.now() - start > timeoutMs) {
        throw new Error(`timeout waiting for ${label}; errors=${JSON.stringify(this.errors)}`);
      }
      await sleep(15);
    }
  }
}

async function createSeat(base: string, name: string): Promise<Seat> {
  const data = await post(base, "/api/rooms", { name });
  return {
    name,
    playerId: String(data.playerId),
    sessionToken: String(data.sessionToken),
    roomCode: String(data.roomCode),
    role: "player",
  };
}

async function joinSeat(base: string, roomCode: string, name: string): Promise<Seat> {
  const data = await post(base, `/api/rooms/${roomCode}/join`, { name });
  return {
    name,
    playerId: String(data.playerId),
    sessionToken: String(data.sessionToken),
    roomCode: String(data.roomCode),
    role: String(data.role ?? "player"),
  };
}

async function spectateSeat(base: string, roomCode: string, name: string): Promise<Seat> {
  const data = await post(base, `/api/rooms/${roomCode}/spectate`, { name });
  return {
    name,
    playerId: String(data.playerId),
    sessionToken: String(data.sessionToken),
    roomCode: String(data.roomCode),
    role: "spectator",
  };
}

async function authed(base: string, seat: Seat): Promise<SocketClient> {
  const client = new SocketClient();
  await client.connect(base);
  client.send({ type: "hello", sessionToken: seat.sessionToken });
  await client.waitFor(() => client.welcome !== null && client.snapshot !== null, `${seat.name} welcome`);
  return client;
}

function coinsOf(client: SocketClient, playerId: string): number {
  return client.snapshot?.players.find((player) => player.id === playerId)?.coins ?? -1;
}

function assertNoTokenLeak(viewers: SocketClient[], tokens: string[], label: string): void {
  for (const viewer of viewers) {
    for (const frame of viewer.frames) {
      const raw = JSON.stringify(frame);
      for (const token of tokens) {
        if (token && raw.includes(token)) {
          throw new Error(`${label}: reconnect token leaked in ${frame.type} frame`);
        }
      }
    }
  }
}

async function testForgedHello(base: string): Promise<string> {
  const host = await createSeat(base, "Host");
  const attacker = new SocketClient();
  await attacker.connect(base);
  attacker.send({ type: "hello", sessionToken: "aa".repeat(24) });
  await attacker.waitFor(() => attacker.errors.some((error) => error.code === "unauthorized"), "forged hello");
  attacker.send({
    type: "command",
    commandId: "forged-cmd-01",
    command: { kind: "income" },
    playerId: host.playerId,
  });
  await attacker.waitFor(
    () => attacker.errors.some((error) => error.message === "Hello first" || error.code === "unauthorized"),
    "command without session",
  );
  attacker.close();
  return "forged tokens and pre-hello commands rejected";
}

async function testSeatHijack(base: string): Promise<string> {
  const host = await createSeat(base, "Host");
  const guest = await joinSeat(base, host.roomCode, "Guest");
  const hostSock = await authed(base, host);
  const guestSock = await authed(base, guest);
  hostSock.send({ type: "start" });
  await hostSock.waitFor(() => hostSock.snapshot?.phaseKind === "awaitAction", "start");
  await guestSock.waitFor(() => guestSock.snapshot?.started === true, "guest started");

  const before = coinsOf(hostSock, host.playerId);
  guestSock.send({
    type: "command",
    commandId: "hijack-cmd-01",
    command: { kind: "income" },
    playerId: host.playerId,
  });
  await guestSock.waitFor(() => guestSock.errors.some((error) => error.code === "spoofed_player"), "spoof reject");
  await sleep(50);
  if (coinsOf(hostSock, host.playerId) !== before) {
    throw new Error("seat hijack mutated victim coins");
  }

  const thief = new SocketClient();
  await thief.connect(base);
  thief.send({ type: "hello", sessionToken: guest.sessionToken.slice(0, 20) + "deadbeefdeadbeefdead" });
  await thief.waitFor(() => thief.errors.some((error) => error.code === "unauthorized"), "truncated token");
  thief.close();
  hostSock.close();
  guestSock.close();
  return "playerId spoof and guessed tokens cannot steal a seat";
}

async function testSpectatorEscalation(base: string): Promise<string> {
  const host = await createSeat(base, "Host");
  const guest = await joinSeat(base, host.roomCode, "Guest");
  const spy = await spectateSeat(base, host.roomCode, "Spy");
  const hostSock = await authed(base, host);
  const guestSock = await authed(base, guest);
  const spySock = await authed(base, spy);
  if (spySock.welcome?.role !== "spectator") {
    throw new Error("spectator hello did not bind spectator role");
  }
  spySock.send({ type: "start" });
  spySock.send({ type: "addBot" });
  spySock.send({
    type: "command",
    commandId: "spy-cmd-0001",
    command: { kind: "income" },
    playerId: host.playerId,
  });
  await spySock.waitFor(
    () => spySock.errors.filter((error) => error.code === "forbidden").length >= 3,
    "spectator forbidden",
  );
  hostSock.send({ type: "start" });
  await hostSock.waitFor(() => hostSock.snapshot?.started === true, "host start");
  await guestSock.waitFor(() => guestSock.snapshot?.started === true, "guest start");
  const before = coinsOf(hostSock, host.playerId);
  spySock.send({
    type: "command",
    commandId: "spy-cmd-0002",
    command: { kind: "income" },
  });
  await spySock.waitFor(
    () => spySock.errors.filter((error) => error.code === "forbidden").length >= 4,
    "spectator command after start",
  );
  await sleep(40);
  if (coinsOf(hostSock, host.playerId) !== before) {
    throw new Error("spectator command mutated the table");
  }
  hostSock.close();
  guestSock.close();
  spySock.close();
  return "spectator start/addBot/command rejected";
}

async function testCrossRoom(base: string): Promise<string> {
  const a = await createSeat(base, "Alpha");
  const a2 = await joinSeat(base, a.roomCode, "Alpha2");
  const b = await createSeat(base, "Bravo");
  const b2 = await joinSeat(base, b.roomCode, "Bravo2");
  const aSock = await authed(base, a);
  const a2Sock = await authed(base, a2);
  const bSock = await authed(base, b);
  const b2Sock = await authed(base, b2);
  aSock.send({ type: "start" });
  bSock.send({ type: "start" });
  await aSock.waitFor(() => aSock.snapshot?.phaseKind === "awaitAction", "room A start");
  await bSock.waitFor(() => bSock.snapshot?.phaseKind === "awaitAction", "room B start");

  const bCoins = coinsOf(bSock, b.playerId);
  aSock.send({
    type: "command",
    commandId: "cross-cmd-01",
    command: { kind: "income" },
    playerId: b.playerId,
  });
  await aSock.waitFor(() => aSock.errors.some((error) => error.code === "spoofed_player"), "cross spoof");

  const replay = new SocketClient();
  await replay.connect(base);
  replay.send({ type: "hello", sessionToken: a.sessionToken });
  await replay.waitFor(() => replay.welcome !== null, "replay hello");
  if (replay.welcome?.roomCode !== a.roomCode) {
    throw new Error(`room A token rebound into ${replay.welcome?.roomCode}`);
  }
  if (replay.welcome?.playerId !== a.playerId) {
    throw new Error("replayed token bound a different occupant");
  }
  await sleep(40);
  if (coinsOf(bSock, b.playerId) !== bCoins) {
    throw new Error("cross-room injection mutated room B");
  }
  if (bSock.snapshot?.roomCode !== b.roomCode) {
    throw new Error("room B snapshot room code changed");
  }

  aSock.close();
  a2Sock.close();
  bSock.close();
  b2Sock.close();
  replay.close();
  return "tokens stay bound to the issuing room; cross-room commands rejected";
}

async function testBroadcastTokenLeak(base: string): Promise<string> {
  const host = await createSeat(base, "Host");
  const guest = await joinSeat(base, host.roomCode, "Guest");
  const spy = await spectateSeat(base, host.roomCode, "Spy");
  const hostSock = await authed(base, host);
  const guestSock = await authed(base, guest);
  const spySock = await authed(base, spy);
  hostSock.send({ type: "start" });
  await hostSock.waitFor(() => hostSock.snapshot?.started === true, "start");
  await guestSock.waitFor(() => guestSock.snapshot?.started === true, "guest start");
  await spySock.waitFor(() => spySock.snapshot?.started === true, "spy start");
  const before = coinsOf(hostSock, host.playerId);
  hostSock.send({ type: "command", commandId: "income-host-1", command: { kind: "income" } });
  await hostSock.waitFor(() => coinsOf(hostSock, host.playerId) === before + 1, "income");
  await guestSock.waitFor(() => coinsOf(guestSock, host.playerId) === before + 1, "guest sees income");

  const tokens = [host.sessionToken, guest.sessionToken, spy.sessionToken];
  assertNoTokenLeak([hostSock, guestSock, spySock], tokens, "broadcast");
  for (const viewer of [hostSock, guestSock, spySock]) {
    const raw = JSON.stringify(viewer.frames);
    for (const token of tokens) {
      if (viewer !== hostSock && token === host.sessionToken && raw.includes(token)) {
        throw new Error("host token leaked");
      }
    }
  }
  // A viewer may see only frames after hello; those frames must not contain anyone's token,
  // including the viewer's own token (the server never echoes sessionToken on WS).
  assertNoTokenLeak([hostSock, guestSock, spySock], tokens, "ws frames");

  hostSock.close();
  guestSock.close();
  spySock.close();
  return "welcome/snapshot/error frames omit every reconnect token";
}

async function testReconnectReplay(base: string): Promise<string> {
  const host = await createSeat(base, "Host");
  const guest = await joinSeat(base, host.roomCode, "Guest");
  const hostSock = await authed(base, host);
  const guestSock = await authed(base, guest);
  hostSock.send({ type: "start" });
  await hostSock.waitFor(() => hostSock.snapshot?.started === true, "start");
  guestSock.close();
  await sleep(40);

  const reconnect = await authed(base, guest);
  if (reconnect.welcome?.playerId !== guest.playerId) {
    throw new Error("reconnect changed occupant");
  }

  const attacker = new SocketClient();
  await attacker.connect(base);
  attacker.send({ type: "hello", sessionToken: "ff".repeat(24) });
  await attacker.waitFor(() => attacker.errors.some((error) => error.code === "unauthorized"), "replay forge");
  attacker.send({
    type: "command",
    commandId: "after-reconn-1",
    command: { kind: "income" },
    playerId: guest.playerId,
  });
  await attacker.waitFor(() => attacker.errors.some((error) => error.code === "unauthorized"), "still unbound");

  hostSock.close();
  reconnect.close();
  attacker.close();
  return "owner reconnect works; forged replay does not";
}

async function testLeakedTokenResidual(base: string): Promise<string> {
  // Residual risk, not a modeled property failure: tokens are bearer credentials
  // and the server never revokes them. Anyone who obtains a token can reconnect.
  const host = await createSeat(base, "Host");
  const guest = await joinSeat(base, host.roomCode, "Guest");
  const guestSock = await authed(base, guest);
  guestSock.close();
  await sleep(30);
  const thief = await authed(base, { ...guest, name: "Thief" });
  if (thief.welcome?.playerId !== guest.playerId) {
    throw new Error("stolen token did not bind the victim seat");
  }
  thief.close();
  return "RESIDUAL: a leaked bearer token still reconnects; server has no revocation API";
}

async function main(): Promise<void> {
  const server = await startServer(0, "127.0.0.1", {
    botDelayMs: 10,
    responseTimeoutMs: 120_000,
  });
  const base = `http://127.0.0.1:${server.port}`;
  const cases: Array<[string, () => Promise<string>]> = [
    ["forged-hello", () => testForgedHello(base)],
    ["seat-hijack", () => testSeatHijack(base)],
    ["spectator-escalation", () => testSpectatorEscalation(base)],
    ["cross-room", () => testCrossRoom(base)],
    ["broadcast-token-leak", () => testBroadcastTokenLeak(base)],
    ["reconnect-replay", () => testReconnectReplay(base)],
    ["residual-leaked-token", () => testLeakedTokenResidual(base)],
  ];

  let failed = 0;
  for (const [name, run] of cases) {
    try {
      const detail = await run();
      console.log(`PASS  ${name}  ${detail}`);
    } catch (error) {
      failed += 1;
      const detail = error instanceof Error ? error.message : String(error);
      console.log(`FAIL  ${name}  ${detail}`);
    }
  }
  await server.close();
  if (failed > 0) {
    console.log("ADVERSARIAL FAIL");
    process.exit(1);
  }
  console.log("ADVERSARIAL PASS");
}

await main();
