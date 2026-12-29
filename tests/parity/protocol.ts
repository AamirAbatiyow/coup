import { startServer } from "../../src/server/index.ts";
import {
  actor,
  assertWireClean,
  Client,
  playUntil,
  sleep,
  table,
  type Command,
} from "./ws.ts";

async function passUntil(clients: Client[], phase: string, label: string): Promise<void> {
  const host = clients[0];
  if (!host) {
    throw new Error("missing host");
  }
  for (let step = 0; step < 24; step += 1) {
    if (host.snapshot?.phaseKind === phase) {
      return;
    }
    let acted = false;
    for (const client of clients) {
      if (client.snapshot?.legal.some((command) => command.kind === "pass")) {
        const before = client.snapshotSeq;
        client.command({ kind: "pass" });
        await client.waitFor(
          () => client.snapshotSeq !== before || host.snapshot?.phaseKind === phase,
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
  throw new Error(`did not reach ${label}; phase=${host.snapshot?.phaseKind ?? "none"}`);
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
  return `race resolved in ${first.snapshot?.phaseKind}`;
}

async function testBlockRace(base: string): Promise<string> {
  const clients = await table(base, 3);
  const first = actor(clients);
  first.command({ kind: "foreignAid" });
  await first.waitFor(() => first.snapshot?.phaseKind === "awaitBlock", "foreign aid block window");
  await Promise.all(
    clients.map((client) => client.waitFor(() => client.snapshot?.phaseKind === "awaitBlock", "block snapshot")),
  );
  const blockers = clients.filter((client) =>
    client.snapshot?.legal.some((command) => command.kind === "block"),
  );
  if (blockers.length < 2) {
    throw new Error("need two eligible blockers");
  }
  blockers[0]!.command({ kind: "block", role: "duke" }, "block-race-aaaa");
  blockers[1]!.command({ kind: "block", role: "duke" }, "block-race-bbbb");
  await first.waitFor(
    () =>
      first.snapshot?.phaseKind === "awaitBlockChallenge" ||
      first.snapshot?.phaseKind === "awaitAction" ||
      first.snapshot?.phaseKind === "awaitLoseInfluence",
    "block race resolution",
  );
  await sleep(80);
  const blocks = first.snapshot?.log.filter((line) => line.toLowerCase().includes("block")).length ?? 0;
  if (blocks < 1) {
    throw new Error("concurrent blocks produced no block");
  }
  assertWireClean(clients);
  return `block race ended in ${first.snapshot?.phaseKind}`;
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
  return "duplicate commandId ignored";
}

async function testStaleIds(base: string): Promise<string> {
  const clients = await table(base, 3);
  const current = actor(clients);
  const staleTurn = current.snapshot?.turnId;
  const staleWindow = current.snapshot?.windowId;
  if (staleTurn == null || staleWindow == null) {
    throw new Error("snapshot missing turnId/windowId");
  }
  current.command({ kind: "income" }, "fresh-income-01", { turnId: staleTurn, windowId: staleWindow });
  await current.waitFor(() => current.snapshot?.phaseKind === "awaitAction" && current.snapshot.turn > 1, "income applied");
  const coins = current.snapshot?.players.find((player) => player.id === current.playerId)?.coins;
  current.command({ kind: "income" }, "stale-turn-0001", { turnId: staleTurn, windowId: staleWindow });
  await current.waitFor(
    () => current.errors.some((error) => error.code === "stale_turn" || error.code === "stale_window"),
    "stale turn/window rejected",
  );
  const after = current.snapshot?.players.find((player) => player.id === current.playerId)?.coins;
  if (after !== coins) {
    throw new Error("stale command mutated coins");
  }
  const next = actor(clients);
  next.command({ kind: "tax" }, "open-tax-window");
  await next.waitFor(() => next.snapshot?.phaseKind === "awaitActionChallenge", "tax window");
  const windowNow = next.snapshot?.windowId;
  const challenger = clients.find((client) => client.playerId !== next.playerId);
  if (!challenger || windowNow == null) {
    throw new Error("missing challenger or window");
  }
  challenger.command({ kind: "pass" }, "stale-window-pass", {
    turnId: next.snapshot?.turnId ?? 0,
    windowId: staleWindow,
  });
  await challenger.waitFor(() => challenger.errors.some((error) => error.code === "stale_window"), "stale window");
  if (next.snapshot?.phaseKind !== "awaitActionChallenge") {
    throw new Error("stale window command changed phase");
  }
  return "stale turnId and windowId rejected";
}

async function testReconnect(base: string, phase: string): Promise<string> {
  const clients = await table(base, 3);
  const current = actor(clients);
  if (phase === "awaitActionChallenge") {
    current.command({ kind: "tax" });
    await current.waitFor(() => current.snapshot?.phaseKind === "awaitActionChallenge", phase);
  } else if (phase === "awaitBlock") {
    current.command({ kind: "foreignAid" });
    await current.waitFor(() => current.snapshot?.phaseKind === "awaitBlock", phase);
  } else if (phase === "awaitProve") {
    current.command({ kind: "tax" });
    await current.waitFor(() => current.snapshot?.phaseKind === "awaitActionChallenge", "tax challenge");
    const challenger = clients.find((client) => client.playerId !== current.playerId);
    if (!challenger) {
      throw new Error("missing challenger");
    }
    challenger.command({ kind: "challenge" });
    await current.waitFor(() => current.snapshot?.phaseKind === "awaitProve", phase);
  } else if (phase === "awaitExchange") {
    current.command({ kind: "exchange" });
    await current.waitFor(
      () =>
        current.snapshot?.phaseKind === "awaitExchange" ||
        current.snapshot?.phaseKind === "awaitActionChallenge",
      "exchange declared",
    );
    if (current.snapshot?.phaseKind === "awaitActionChallenge") {
      await passUntil(clients, "awaitExchange", phase);
    }
  } else if (phase !== "awaitAction") {
    throw new Error(`unsupported reconnect phase ${phase}`);
  }
  const victim =
    clients.find((client) => client.snapshot?.waitingOn.includes(client.playerId)) ?? clients[0];
  if (!victim) {
    throw new Error("no victim");
  }
  const beforeCards = JSON.stringify(victim.snapshot?.you?.cards ?? []);
  const beforePhase = victim.snapshot?.phaseKind;
  const beforeWindow = victim.snapshot?.windowId;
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
  if (JSON.stringify(victim.snapshot?.you?.cards ?? []) !== beforeCards) {
    throw new Error("reconnect changed private cards");
  }
  if (victim.snapshot?.windowId !== beforeWindow) {
    throw new Error("reconnect changed windowId");
  }
  if (victim.snapshot?.you?.id !== victim.playerId) {
    throw new Error("reconnect lost seat");
  }
  assertWireClean(clients);
  return `${phase} restored for ${victim.name}`;
}

async function testFullGame(base: string, count: number): Promise<string> {
  const clients = await table(base, count);
  const spectator = new Client(`Spy${count}`);
  await spectator.spectate(base, clients[0]!.roomCode);
  await playUntil(clients, (tableClients) => tableClients[0]?.snapshot?.phaseKind === "gameOver", `${count}p game`);
  const winner = clients[0]?.snapshot?.winnerId;
  if (!winner) {
    throw new Error("missing winner");
  }
  assertWireClean(clients, [spectator]);
  if ((spectator.snapshot?.you?.cards.length ?? 0) !== 0) {
    throw new Error("spectator snapshot included cards");
  }
  return `${count}p winner ${winner}`;
}

async function testSpoofAndSchema(base: string): Promise<string> {
  const clients = await table(base, 3);
  const [host, other] = clients;
  if (!host || !other) {
    throw new Error("missing clients");
  }
  other.send({
    type: "command",
    commandId: "spoof-command-1",
    command: { kind: "income" },
    playerId: host.playerId,
  });
  await other.waitFor(() => other.errors.some((error) => error.code === "spoofed_player"), "spoof reject");
  other.send("{not json");
  await other.waitFor(() => other.errors.some((error) => error.code === "malformed"), "malformed");
  return "spoof and malformed payloads rejected";
}

export async function runProtocolSuite(): Promise<string[]> {
  const server = await startServer(0, "127.0.0.1", {
    seed: 42,
    botDelayMs: 10,
    responseTimeoutMs: 120_000,
  });
  const base = `http://127.0.0.1:${server.port}`;
  const results: string[] = [];
  const cases: Array<[string, () => Promise<string>]> = [
    ["race-challenge", () => testRace(base)],
    ["race-block", () => testBlockRace(base)],
    ["idempotency", () => testIdempotency(base)],
    ["stale-ids", () => testStaleIds(base)],
    ["spoof-schema", () => testSpoofAndSchema(base)],
    ["reconnect-awaitAction", () => testReconnect(base, "awaitAction")],
    ["reconnect-awaitActionChallenge", () => testReconnect(base, "awaitActionChallenge")],
    ["reconnect-awaitProve", () => testReconnect(base, "awaitProve")],
    ["reconnect-awaitBlock", () => testReconnect(base, "awaitBlock")],
    ["reconnect-awaitExchange", () => testReconnect(base, "awaitExchange")],
    ["game-2", () => testFullGame(base, 2)],
    ["game-3", () => testFullGame(base, 3)],
    ["game-4", () => testFullGame(base, 4)],
    ["game-5", () => testFullGame(base, 5)],
    ["game-6", () => testFullGame(base, 6)],
  ];
  try {
    for (const [name, run] of cases) {
      const detail = await run();
      results.push(`${name}: ${detail}`);
      console.log(`PASS  protocol  ${name}  ${detail}`);
    }
  } finally {
    await Promise.race([server.close(), sleep(1500)]);
  }
  return results;
}

export type { Command };
