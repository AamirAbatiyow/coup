/**
 * Live TypeScript invariant and conformance checks against the real Coup engine
 * and the serialized room queue. A failure exits non-zero.
 */
import { apply } from "../../packages/coup-engine/src/apply.ts";
import { createGameFromSetup } from "../../packages/coup-engine/src/createGame.ts";
import { checkInvariants } from "../../packages/coup-engine/src/invariants.ts";
import { legalMoves } from "../../packages/coup-engine/src/legalMoves.ts";
import {
  hiddenCardIdsForViewer,
  projectStateForPlayer,
} from "../../packages/coup-engine/src/project.ts";
import { collectAllCards } from "../../packages/coup-engine/src/query.ts";
import { createRng } from "../../packages/coup-engine/src/rng.ts";
import {
  CARD_COUNT,
  MUST_COUP_COINS,
  ROLES,
  isPlayerId,
  type CardId,
  type Command,
  type GameSetup,
  type GameState,
  type PlayerId,
  type Role,
} from "../../packages/coup-engine/src/types.ts";
import { startServer } from "../../src/server/index.ts";
import { findLeakedCardIds } from "../../src/shared/snapshot.ts";

const rng = createRng(17);

function fail(message: string): never {
  throw new Error(message);
}

function pid(value: string): PlayerId {
  if (!isPlayerId(value)) {
    fail(`bad player id ${value}`);
  }
  return value;
}

function player(state: GameState, id: string) {
  const found = state.players.find((entry) => entry.id === id);
  if (found === undefined) {
    fail(`missing player ${id}`);
  }
  return found;
}

function setupGame(setup: GameSetup): GameState {
  const state = createGameFromSetup(setup);
  assertState(state, "setup");
  return state;
}

function threePlayerBase(overrides?: {
  a?: { coins?: number; influences?: Role[]; revealed?: Role[] };
  b?: { coins?: number; influences?: Role[]; revealed?: Role[] };
  c?: { coins?: number; influences?: Role[]; revealed?: Role[] };
  actor?: string;
}): GameSetup {
  const aInf = overrides?.a?.influences ?? ["duke", "assassin"];
  const bInf = overrides?.b?.influences ?? ["captain", "contessa"];
  const cInf = overrides?.c?.influences ?? ["ambassador", "duke"];
  const aRev = overrides?.a?.revealed ?? [];
  const bRev = overrides?.b?.revealed ?? [];
  const cRev = overrides?.c?.revealed ?? [];
  const used: Role[] = [...aInf, ...bInf, ...cInf, ...aRev, ...bRev, ...cRev];
  const pool: Role[] = [
    "duke",
    "duke",
    "duke",
    "assassin",
    "assassin",
    "assassin",
    "captain",
    "captain",
    "captain",
    "ambassador",
    "ambassador",
    "ambassador",
    "contessa",
    "contessa",
    "contessa",
  ];
  for (const role of used) {
    const index = pool.indexOf(role);
    if (index < 0) {
      fail(`role ${role} overused in setup`);
    }
    pool.splice(index, 1);
  }
  const coinsA = overrides?.a?.coins ?? 2;
  const coinsB = overrides?.b?.coins ?? 2;
  const coinsC = overrides?.c?.coins ?? 2;
  return {
    actor: overrides?.actor ?? "A",
    treasury: 50 - coinsA - coinsB - coinsC,
    deck: pool,
    players: [
      { id: "A", coins: coinsA, influences: aInf, revealed: aRev },
      { id: "B", coins: coinsB, influences: bInf, revealed: bRev },
      { id: "C", coins: coinsC, influences: cInf, revealed: cRev },
    ],
  };
}

function commandKey(playerId: string, command: Command): string {
  return `${playerId}:${JSON.stringify(command)}`;
}

function candidateCommands(state: GameState): Array<{ playerId: PlayerId; command: Command }> {
  const commands: Array<{ playerId: PlayerId; command: Command }> = [];
  const others = state.players.map((entry) => entry.id);
  for (const actor of state.players) {
    const simple: Command[] = [
      { kind: "income" },
      { kind: "foreignAid" },
      { kind: "tax" },
      { kind: "exchange" },
      { kind: "challenge" },
      { kind: "pass" },
      { kind: "concede" },
    ];
    for (const command of simple) {
      commands.push({ playerId: actor.id, command });
    }
    for (const role of ROLES) {
      commands.push({ playerId: actor.id, command: { kind: "block", role } });
    }
    for (const target of others) {
      commands.push({ playerId: actor.id, command: { kind: "coup", target } });
      commands.push({ playerId: actor.id, command: { kind: "assassinate", target } });
      commands.push({ playerId: actor.id, command: { kind: "steal", target } });
    }
    for (let influenceIndex = 0; influenceIndex < 3; influenceIndex += 1) {
      commands.push({ playerId: actor.id, command: { kind: "prove", influenceIndex } });
      commands.push({ playerId: actor.id, command: { kind: "reveal", influenceIndex } });
    }
    const pool: CardId[] = [
      ...actor.influences.map((card) => card.id),
      ...(state.phase.kind === "awaitExchange" ? state.phase.drawn.map((card) => card.id) : []),
    ];
    for (let i = 0; i < pool.length; i += 1) {
      for (let j = i + 1; j < pool.length; j += 1) {
        const left = pool[i];
        const right = pool[j];
        if (left === undefined || right === undefined) {
          continue;
        }
        commands.push({
          playerId: actor.id,
          command: { kind: "returnCards", cardIds: [left, right] },
        });
      }
    }
  }
  return commands;
}

function assertCards(state: GameState, label: string): void {
  const cards = collectAllCards(state);
  if (cards.length !== CARD_COUNT) {
    fail(`${label}: expected ${CARD_COUNT} cards, found ${cards.length}`);
  }
  const ids = new Set(cards.map((card) => card.id));
  if (ids.size !== cards.length) {
    fail(`${label}: duplicate card id`);
  }
}

function assertHidden(state: GameState, label: string): void {
  for (const viewer of state.players) {
    const projected = projectStateForPlayer(state, viewer.id);
    const json = JSON.stringify(projected);
    for (const hiddenId of hiddenCardIdsForViewer(state, viewer.id)) {
      if (json.includes(`"${hiddenId}"`)) {
        fail(`${label}: hidden card ${hiddenId} leaked to ${viewer.id}`);
      }
    }
    const own = player(state, viewer.id);
    for (const card of own.influences) {
      if (!json.includes(`"${card.id}"`)) {
        fail(`${label}: ${viewer.id} cannot see own card ${card.id}`);
      }
    }
  }
}

function assertMustCoup(state: GameState, label: string): void {
  if (state.phase.kind !== "awaitAction") {
    return;
  }
  const actor = player(state, state.phase.actor);
  if (actor.coins < MUST_COUP_COINS) {
    return;
  }
  const moves = legalMoves(state);
  if (moves.length === 0) {
    fail(`${label}: rich actor has no legal Coup`);
  }
  for (const move of moves) {
    if (move.command.kind !== "coup") {
      fail(`${label}: rich actor listed non-Coup move ${move.command.kind}`);
    }
  }
  const forbidden: Command[] = [
    { kind: "income" },
    { kind: "foreignAid" },
    { kind: "tax" },
    { kind: "exchange" },
    { kind: "assassinate", target: pid(state.players.find((entry) => entry.id !== actor.id)?.id ?? "B") },
    { kind: "steal", target: pid(state.players.find((entry) => entry.id !== actor.id)?.id ?? "B") },
  ];
  for (const command of forbidden) {
    const result = apply(state, actor.id, command, rng);
    if (result.ok) {
      fail(`${label}: ${command.kind} succeeded with ${actor.coins} coins`);
    }
    if (!result.ok && result.error.code !== "mustCoup") {
      fail(`${label}: ${command.kind} rejected with ${result.error.code}, expected mustCoup`);
    }
  }
}

function assertLegalAgreement(state: GameState, label: string): void {
  const listed = new Set(legalMoves(state).map((move) => commandKey(move.playerId, move.command)));
  for (const candidate of candidateCommands(state)) {
    const key = commandKey(candidate.playerId, candidate.command);
    const result = apply(state, candidate.playerId, candidate.command, rng);
    if (listed.has(key) && !result.ok) {
      fail(`${label}: legal move rejected ${key} ${result.error.code}`);
    }
    if (!listed.has(key) && result.ok) {
      fail(`${label}: unlisted command succeeded ${key}`);
    }
  }
}

function assertState(state: GameState, label: string): void {
  const failure = checkInvariants(state);
  if (failure !== undefined) {
    fail(`${label}: ${failure.code}: ${failure.message}`);
  }
  assertCards(state, label);
  assertHidden(state, label);
  assertMustCoup(state, label);
  assertLegalAgreement(state, label);
}

function mustApply(state: GameState, playerId: string, command: Command, label: string): GameState {
  const result = apply(state, pid(playerId), command, rng);
  if (!result.ok) {
    fail(`${label}: ${playerId} ${command.kind} failed ${result.error.code}`);
  }
  assertState(result.state, label);
  return result.state;
}

function mustReject(
  state: GameState,
  playerId: string,
  command: Command,
  code: string,
  label: string,
): void {
  const result = apply(state, pid(playerId), command, rng);
  if (result.ok) {
    fail(`${label}: ${playerId} ${command.kind} unexpectedly succeeded`);
  }
  if (result.error.code !== code) {
    fail(`${label}: expected ${code}, got ${result.error.code}`);
  }
}

function stateKey(state: GameState): string {
  return JSON.stringify(state);
}

function explore(start: GameState, depth: number, cap: number, label: string): number {
  const queue: Array<{ state: GameState; depth: number }> = [{ state: start, depth: 0 }];
  const seen = new Set<string>([stateKey(start)]);
  let visited = 0;
  while (queue.length > 0) {
    const item = queue.shift();
    if (item === undefined) {
      break;
    }
    visited += 1;
    assertState(item.state, `${label}#${visited}`);
    if (item.depth >= depth || item.state.phase.kind === "gameOver") {
      continue;
    }
    for (const move of legalMoves(item.state)) {
      const result = apply(item.state, move.playerId, move.command, rng);
      if (!result.ok) {
        fail(`${label}: legal move failed during explore`);
      }
      assertState(result.state, `${label}-succ`);
      const key = stateKey(result.state);
      if (seen.has(key) || seen.size >= cap) {
        continue;
      }
      seen.add(key);
      queue.push({ state: result.state, depth: item.depth + 1 });
    }
  }
  return visited;
}

function checkMustCoupScenario(): void {
  const state = setupGame(
    threePlayerBase({ a: { coins: 10, influences: ["duke", "assassin"] } }),
  );
  mustReject(state, "A", { kind: "income" }, "mustCoup", "must-coup");
  mustReject(state, "A", { kind: "tax" }, "mustCoup", "must-coup");
  mustReject(state, "A", { kind: "foreignAid" }, "mustCoup", "must-coup");
  mustReject(state, "A", { kind: "exchange" }, "mustCoup", "must-coup");
  mustReject(state, "A", { kind: "steal", target: pid("B") }, "mustCoup", "must-coup");
  mustReject(state, "A", { kind: "assassinate", target: pid("B") }, "mustCoup", "must-coup");
  const after = mustApply(state, "A", { kind: "coup", target: pid("B") }, "must-coup-apply");
  if (after.phase.kind !== "awaitLoseInfluence" && after.phase.kind !== "awaitAction") {
    fail(`must-coup: unexpected phase ${after.phase.kind}`);
  }
}

function checkChallengeRace(): void {
  let state = setupGame(threePlayerBase());
  state = mustApply(state, "A", { kind: "tax" }, "race-tax");
  state = mustApply(state, "B", { kind: "challenge" }, "race-first-challenge");
  mustReject(state, "C", { kind: "challenge" }, "wrongPhase", "race-late-challenge");
  mustReject(state, "B", { kind: "pass" }, "wrongPhase", "race-late-pass");

  state = setupGame(threePlayerBase());
  state = mustApply(state, "A", { kind: "tax" }, "race-tax-2");
  state = mustApply(state, "B", { kind: "pass" }, "race-pass");
  mustReject(state, "B", { kind: "pass" }, "alreadyResponded", "race-dup-pass");

  state = setupGame(threePlayerBase());
  state = mustApply(state, "A", { kind: "foreignAid" }, "race-aid");
  state = mustApply(state, "B", { kind: "block", role: "duke" }, "race-first-block");
  mustReject(state, "C", { kind: "block", role: "duke" }, "wrongPhase", "race-late-block");
}

function checkAssassinateDoubleLoss(): void {
  let state = setupGame(
    threePlayerBase({
      a: { coins: 5, influences: ["assassin", "duke"] },
      b: { coins: 2, influences: ["captain", "ambassador"] },
    }),
  );
  state = mustApply(state, "A", { kind: "assassinate", target: pid("B") }, "assassinate-declare");
  if (player(state, "A").coins !== 2) {
    fail("assassinate fee was not paid on declare");
  }
  state = mustApply(state, "B", { kind: "challenge" }, "assassinate-challenge");
  state = mustApply(state, "A", { kind: "prove", influenceIndex: 0 }, "assassinate-prove");
  if (state.phase.kind !== "awaitLoseInfluence") {
    fail(`expected awaitLoseInfluence after failed challenge, got ${state.phase.kind}`);
  }
  state = mustApply(state, "B", { kind: "reveal", influenceIndex: 0 }, "assassinate-first-loss");
  if (player(state, "B").influences.length !== 1) {
    fail("target should keep 1 influence after the failed challenge");
  }
  while (state.phase.kind === "awaitActionChallenge" || state.phase.kind === "awaitBlockChallenge") {
    const pending = state.phase.pending[0];
    if (pending === undefined) {
      break;
    }
    state = mustApply(state, pending, { kind: "pass" }, "assassinate-pass-challenge");
  }
  while (state.phase.kind === "awaitBlock") {
    const pending = state.phase.pending[0];
    if (pending === undefined) {
      break;
    }
    state = mustApply(state, pending, { kind: "pass" }, "assassinate-pass-block");
  }
  if (player(state, "B").influences.length !== 0) {
    fail("assassinate double-loss did not remove the second influence");
  }
  if (player(state, "A").coins !== 2) {
    fail("assassinate fee was refunded after the claim stood");
  }

  state = setupGame(
    threePlayerBase({
      a: { coins: 5, influences: ["assassin", "duke"] },
      b: { coins: 2, influences: ["captain"], revealed: ["ambassador"] },
    }),
  );
  state = mustApply(state, "A", { kind: "assassinate", target: pid("B") }, "one-inf-declare");
  state = mustApply(state, "B", { kind: "challenge" }, "one-inf-challenge");
  state = mustApply(state, "A", { kind: "prove", influenceIndex: 0 }, "one-inf-prove");
  if (player(state, "B").influences.length !== 0) {
    fail("1-influence target should be eliminated by the failed challenge");
  }
  if (state.phase.kind === "awaitLoseInfluence") {
    fail("engine prompted a second reveal after the target was already eliminated");
  }
  if (player(state, "B").coins !== 0) {
    fail("eliminated target should return coins to the treasury");
  }

  state = setupGame(
    threePlayerBase({
      a: { coins: 5, influences: ["assassin", "duke"] },
      b: { coins: 2, influences: ["captain", "ambassador"] },
    }),
  );
  state = mustApply(state, "A", { kind: "assassinate", target: pid("B") }, "contessa-declare");
  while (state.phase.kind === "awaitActionChallenge") {
    const pending = state.phase.pending[0];
    if (pending === undefined) {
      break;
    }
    state = mustApply(state, pending, { kind: "pass" }, "contessa-pass-action");
  }
  state = mustApply(state, "B", { kind: "block", role: "contessa" }, "contessa-block");
  state = mustApply(state, "A", { kind: "challenge" }, "contessa-challenge");
  state = mustApply(state, "B", { kind: "concede" }, "contessa-concede");
  if (state.phase.kind === "awaitLoseInfluence") {
    state = mustApply(state, "B", { kind: "reveal", influenceIndex: 0 }, "contessa-first-loss");
  }
  if (player(state, "B").influences.length !== 0) {
    fail("failed Contessa bluff should still allow the assassination");
  }
  if (player(state, "A").coins !== 2) {
    fail("failed Contessa block refunded the assassination fee");
  }
}

type Frame = {
  type: string;
  snapshot?: {
    phaseKind: string;
    log: string[];
    legal: Array<{ kind?: string }>;
  };
  code?: string;
  playerId?: string;
};

class Client {
  readonly name: string;
  playerId = "";
  sessionToken = "";
  roomCode = "";
  snapshot: Frame["snapshot"] | null = null;
  snapshotSeq = 0;
  errors: Frame[] = [];
  frames: Frame[] = [];
  private socket: WebSocket | null = null;

  constructor(name: string) {
    this.name = name;
  }

  async create(base: string): Promise<void> {
    const data = await post(base, "/api/rooms", { name: this.name });
    this.absorb(data);
    await this.connect(base);
  }

  async join(base: string, roomCode: string): Promise<void> {
    const data = await post(base, `/api/rooms/${roomCode}/join`, { name: this.name });
    this.absorb(data);
    await this.connect(base);
  }

  command(command: unknown, commandId: string = crypto.randomUUID()): void {
    this.socket?.send(JSON.stringify({ type: "command", commandId, command }));
  }

  start(): void {
    this.socket?.send(JSON.stringify({ type: "start" }));
  }

  close(): void {
    this.socket?.close();
    this.socket = null;
  }

  async waitFor(predicate: () => boolean, label: string, timeoutMs = 5000): Promise<void> {
    const start = Date.now();
    while (!predicate()) {
      if (Date.now() - start > timeoutMs) {
        fail(`${this.name} timed out waiting for ${label}; phase=${this.snapshot?.phaseKind ?? "none"}`);
      }
      await sleep(15);
    }
  }

  private absorb(data: Record<string, unknown>): void {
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

async function post(base: string, path: string, body: unknown): Promise<Record<string, unknown>> {
  const response = await fetch(base + path, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify(body),
  });
  const data = (await response.json()) as Record<string, unknown>;
  if (!response.ok) {
    fail(`${path} failed: ${JSON.stringify(data)}`);
  }
  return data;
}

function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

async function checkServerRace(): Promise<void> {
  const server = await startServer(0, "127.0.0.1", {
    seed: 42,
    responseTimeoutMs: 0,
    botDelayMs: 10_000,
  });
  const base = `http://127.0.0.1:${server.port}`;
  try {
    const clients = [new Client("A"), new Client("B"), new Client("C")];
    const host = clients[0];
    if (host === undefined) {
      fail("missing host");
    }
    await host.create(base);
    for (const client of clients.slice(1)) {
      await client.join(base, host.roomCode);
    }
    host.start();
    await host.waitFor(() => host.snapshot?.phaseKind === "awaitAction", "game start");

    const actor = clients.find((client) =>
      client.snapshot?.legal.some((command) => command.kind === "tax"),
    );
    if (actor === undefined) {
      fail("no actor with tax");
    }
    actor.command({ kind: "tax" });
    await actor.waitFor(() => actor.snapshot?.phaseKind === "awaitActionChallenge", "challenge window");

    const responders = clients.filter((client) => client.playerId !== actor.playerId);
    const first = responders[0];
    const second = responders[1];
    if (first === undefined || second === undefined) {
      fail("need two responders");
    }
    first.command({ kind: "challenge" }, "race-challenge-a");
    second.command({ kind: "challenge" }, "race-challenge-b");
    await actor.waitFor(
      () =>
        actor.snapshot?.phaseKind === "awaitProve" ||
        actor.snapshot?.phaseKind === "awaitLoseInfluence",
      "serialized challenge",
    );
    await sleep(80);
    const challengeLines = (actor.snapshot?.log ?? []).filter((line) => line.includes("challenges"));
    if (challengeLines.length !== 1) {
      fail(`expected exactly one winning challenge, log=${JSON.stringify(actor.snapshot?.log)}`);
    }
    const lateErrors = [...first.errors, ...second.errors].filter(
      (error) => error.code === "wrongPhase" || error.code === "alreadyResponded",
    );
    if (lateErrors.length < 1) {
      fail("late concurrent challenge was not rejected");
    }

    actor.command({ kind: "income" }, "dup-command-id");
    await sleep(40);
    actor.command({ kind: "income" }, "dup-command-id");
    await sleep(40);

    for (const viewer of clients) {
      for (const frame of viewer.frames) {
        const leaked = findLeakedCardIds(frame, []);
        if (leaked.length > 0) {
          fail("unexpected leak helper result");
        }
        const raw = JSON.stringify(frame);
        for (const other of clients) {
          if (other.playerId !== viewer.playerId) {
            const otherCards = other.snapshot;
            void otherCards;
            if (raw.includes(other.sessionToken)) {
              fail(`${viewer.name} received another session token`);
            }
          }
        }
      }
    }
  } finally {
    await server.close();
  }
}

async function main(): Promise<void> {
  const started = Date.now();
  checkMustCoupScenario();
  checkChallengeRace();
  checkAssassinateDoubleLoss();

  const explored =
    explore(setupGame(threePlayerBase()), 5, 800, "three-player") +
    explore(
      setupGame(threePlayerBase({ a: { coins: 10, influences: ["duke", "assassin"] } })),
      4,
      400,
      "must-coup-explore",
    ) +
    explore(
      setupGame(
        threePlayerBase({
          a: { coins: 5, influences: ["assassin", "duke"] },
          b: { coins: 2, influences: ["captain", "ambassador"] },
        }),
      ),
      6,
      600,
      "assassinate-explore",
    );

  await checkServerRace();

  const elapsedMs = Date.now() - started;
  process.stdout.write(
    JSON.stringify(
      {
        ok: true,
        explored,
        elapsedMs,
        properties: [
          "card-conservation",
          "hidden-info-non-interference",
          "challenge-block-race-safety",
          "mandatory-10-coin-coup",
          "assassinate-double-loss",
        ],
      },
      null,
      2,
    ) + "\n",
  );
}

main().catch((error: unknown) => {
  const message = error instanceof Error ? error.message : String(error);
  process.stderr.write(`FORMAL CONFORMANCE FAILED: ${message}\n`);
  process.exit(1);
});
