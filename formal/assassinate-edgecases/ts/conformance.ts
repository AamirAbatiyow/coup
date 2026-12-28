import {
  defaultEngineDist,
  loadEngine,
  type Command,
  type Engine,
  type GameSetup,
  type GameState,
  type Role,
} from "./engine.js";

export type CaseResult = {
  id: string;
  title: string;
  ok: boolean;
  detail: string;
};

function poolMinus(used: Role[]): Role[] {
  const pool: Role[] = [
    "duke", "duke", "duke",
    "assassin", "assassin", "assassin",
    "captain", "captain", "captain",
    "ambassador", "ambassador", "ambassador",
    "contessa", "contessa", "contessa",
  ];
  for (const role of used) {
    const index = pool.indexOf(role);
    if (index < 0) {
      throw new Error(`role ${role} overused`);
    }
    pool.splice(index, 1);
  }
  return pool;
}

function setup(
  engine: Engine,
  seats: {
    a: { coins: number; influences: Role[]; revealed?: Role[] };
    b: { coins: number; influences: Role[]; revealed?: Role[] };
    c: { coins: number; influences: Role[]; revealed?: Role[] };
  },
): GameState {
  const used: Role[] = [
    ...seats.a.influences,
    ...(seats.a.revealed ?? []),
    ...seats.b.influences,
    ...(seats.b.revealed ?? []),
    ...seats.c.influences,
    ...(seats.c.revealed ?? []),
  ];
  const spec: GameSetup = {
    actor: "A",
    treasury: 50 - seats.a.coins - seats.b.coins - seats.c.coins,
    deck: poolMinus(used),
    players: [
      { id: "A", coins: seats.a.coins, influences: seats.a.influences, revealed: seats.a.revealed ?? [] },
      { id: "B", coins: seats.b.coins, influences: seats.b.influences, revealed: seats.b.revealed ?? [] },
      { id: "C", coins: seats.c.coins, influences: seats.c.influences, revealed: seats.c.revealed ?? [] },
    ],
  };
  return engine.createGameFromSetup(spec);
}

function player(state: GameState, id: string) {
  const found = state.players.find((entry) => entry.id === id);
  if (found === undefined) {
    throw new Error(`missing ${id}`);
  }
  return found;
}

function must(engine: Engine, rng: { next(): number }, state: GameState, who: string, command: Command): GameState {
  const result = engine.apply(state, who, command, rng);
  if (!result.ok) {
    throw new Error(`${who} ${command.kind} failed: ${result.error.code} ${result.error.message}`);
  }
  const failure = engine.checkInvariants(result.state);
  if (failure !== undefined) {
    throw new Error(`invariant ${failure.code}: ${failure.message}`);
  }
  return result.state;
}

function passWindow(engine: Engine, rng: { next(): number }, state: GameState): GameState {
  let next = state;
  while (next.phase.kind === "awaitActionChallenge" || next.phase.kind === "awaitBlockChallenge") {
    const pending = next.phase.pending?.[0];
    if (pending === undefined) {
      break;
    }
    next = must(engine, rng, next, pending, { kind: "pass" });
  }
  return next;
}

function revealIf(engine: Engine, rng: { next(): number }, state: GameState, who: string): GameState {
  if (state.phase.kind === "awaitLoseInfluence" && state.phase.player === who) {
    return must(engine, rng, state, who, { kind: "reveal", influenceIndex: 0 });
  }
  return state;
}

function check(id: string, title: string, ok: boolean, detail: string): CaseResult {
  return { id, title, ok, detail };
}

async function runCase(id: string, title: string, body: () => CaseResult): Promise<CaseResult> {
  try {
    return body();
  } catch (error) {
    const detail = error instanceof Error ? error.message : String(error);
    return check(id, title, false, detail);
  }
}

export async function runConformance(engineDir = defaultEngineDist()): Promise<CaseResult[]> {
  const engine = await loadEngine(engineDir);
  const rng = engine.createRng(1);

  return [
    await runCase(
      "EC1",
      "2-influence target challenges Assassinate, loses, then loses the assassination influence",
      () => {
        let state = setup(engine, {
          a: { coins: 5, influences: ["assassin", "duke"] },
          b: { coins: 2, influences: ["captain", "ambassador"] },
          c: { coins: 2, influences: ["contessa", "duke"] },
        });
        state = must(engine, rng, state, "A", { kind: "assassinate", target: "B" });
        state = must(engine, rng, state, "B", { kind: "challenge" });
        state = must(engine, rng, state, "A", { kind: "prove", influenceIndex: 0 });
        const prompted = state.phase.kind === "awaitLoseInfluence" && state.phase.player === "B";
        state = revealIf(engine, rng, state, "B");
        const afterChallenge = player(state, "B").influences.length === 1;
        state = passWindow(engine, rng, state);
        const blockWindow = state.phase.kind === "awaitBlock";
        if (state.phase.kind === "awaitBlock") {
          const pending = state.phase.pending?.[0];
          if (pending !== undefined) {
            state = must(engine, rng, state, pending, { kind: "pass" });
          }
        }
        const eliminated = player(state, "B").influences.length === 0;
        const notStuck = state.phase.kind !== "awaitLoseInfluence";
        const feeSpent = player(state, "A").coins === 2;
        return check(
          "EC1",
          "2-influence target challenges Assassinate, loses, then loses the assassination influence",
          prompted && afterChallenge && blockWindow && eliminated && notStuck && feeSpent,
          JSON.stringify({ prompted, afterChallenge, blockWindow, eliminated, notStuck, feeSpent, phase: state.phase.kind }),
        );
      },
    ),
    await runCase(
      "EC2",
      "1-influence target challenges Assassinate, loses, and is eliminated with no second prompt",
      () => {
        let state = setup(engine, {
          a: { coins: 5, influences: ["assassin", "duke"] },
          b: { coins: 2, influences: ["captain"], revealed: ["ambassador"] },
          c: { coins: 2, influences: ["contessa", "duke"] },
        });
        state = must(engine, rng, state, "A", { kind: "assassinate", target: "B" });
        state = must(engine, rng, state, "B", { kind: "challenge" });
        state = must(engine, rng, state, "A", { kind: "prove", influenceIndex: 0 });
        const eliminated = player(state, "B").influences.length === 0;
        const notStuck = state.phase.kind !== "awaitLoseInfluence";
        const coinsReturned = player(state, "B").coins === 0;
        const feeSpent = player(state, "A").coins === 2;
        return check(
          "EC2",
          "1-influence target challenges Assassinate, loses, and is eliminated with no second prompt",
          eliminated && notStuck && coinsReturned && feeSpent,
          JSON.stringify({ eliminated, notStuck, coinsReturned, feeSpent, phase: state.phase.kind }),
        );
      },
    ),
    await runCase(
      "EC3",
      "Third-party failed challenge still leaves the target a Contessa block window",
      () => {
        let state = setup(engine, {
          a: { coins: 5, influences: ["assassin", "duke"] },
          b: { coins: 2, influences: ["captain", "ambassador"] },
          c: { coins: 2, influences: ["contessa", "duke"] },
        });
        state = must(engine, rng, state, "A", { kind: "assassinate", target: "B" });
        state = must(engine, rng, state, "C", { kind: "challenge" });
        state = must(engine, rng, state, "A", { kind: "prove", influenceIndex: 0 });
        state = revealIf(engine, rng, state, "C");
        state = passWindow(engine, rng, state);
        const cLost = player(state, "C").influences.length === 1;
        const blockWindow = state.phase.kind === "awaitBlock" && (state.phase.pending ?? []).includes("B");
        const bStillTwo = player(state, "B").influences.length === 2;
        let canBlock = false;
        if (blockWindow) {
          const blocked = engine.apply(state, "B", { kind: "block", role: "contessa" }, rng);
          canBlock = blocked.ok && blocked.state.phase.kind === "awaitBlockChallenge";
        }
        return check(
          "EC3",
          "Third-party failed challenge still leaves the target a Contessa block window",
          cLost && blockWindow && bStillTwo && canBlock,
          JSON.stringify({ cLost, blockWindow, bStillTwo, canBlock, phase: state.phase.kind }),
        );
      },
    ),
    await runCase(
      "EC4A",
      "2-influence Contessa bluff loses the challenge and then the assassination",
      () => {
        let state = setup(engine, {
          a: { coins: 5, influences: ["assassin", "duke"] },
          b: { coins: 2, influences: ["captain", "ambassador"] },
          c: { coins: 2, influences: ["contessa", "duke"] },
        });
        state = must(engine, rng, state, "A", { kind: "assassinate", target: "B" });
        state = passWindow(engine, rng, state);
        state = must(engine, rng, state, "B", { kind: "block", role: "contessa" });
        state = must(engine, rng, state, "A", { kind: "challenge" });
        state = must(engine, rng, state, "B", { kind: "concede" });
        state = revealIf(engine, rng, state, "B");
        const eliminated = player(state, "B").influences.length === 0;
        const notStuck = state.phase.kind !== "awaitLoseInfluence";
        const feeSpent = player(state, "A").coins === 2;
        return check(
          "EC4A",
          "2-influence Contessa bluff loses the challenge and then the assassination",
          eliminated && notStuck && feeSpent,
          JSON.stringify({ eliminated, notStuck, feeSpent, phase: state.phase.kind, bInf: player(state, "B").influences.length }),
        );
      },
    ),
    await runCase(
      "EC4B",
      "1-influence Contessa bluff is eliminated immediately with no second prompt",
      () => {
        let state = setup(engine, {
          a: { coins: 5, influences: ["assassin", "duke"] },
          b: { coins: 2, influences: ["captain"], revealed: ["ambassador"] },
          c: { coins: 2, influences: ["contessa", "duke"] },
        });
        state = must(engine, rng, state, "A", { kind: "assassinate", target: "B" });
        state = passWindow(engine, rng, state);
        state = must(engine, rng, state, "B", { kind: "block", role: "contessa" });
        state = must(engine, rng, state, "A", { kind: "challenge" });
        state = must(engine, rng, state, "B", { kind: "concede" });
        const eliminated = player(state, "B").influences.length === 0;
        const notStuck = state.phase.kind !== "awaitLoseInfluence";
        const feeSpent = player(state, "A").coins === 2;
        return check(
          "EC4B",
          "1-influence Contessa bluff is eliminated immediately with no second prompt",
          eliminated && notStuck && feeSpent,
          JSON.stringify({ eliminated, notStuck, feeSpent, phase: state.phase.kind }),
        );
      },
    ),
    await runCase(
      "EC5A",
      "Uncontested Contessa block does not refund the Assassinate fee",
      () => {
        let state = setup(engine, {
          a: { coins: 5, influences: ["assassin", "duke"] },
          b: { coins: 2, influences: ["contessa", "ambassador"] },
          c: { coins: 2, influences: ["captain", "duke"] },
        });
        state = must(engine, rng, state, "A", { kind: "assassinate", target: "B" });
        state = passWindow(engine, rng, state);
        state = must(engine, rng, state, "B", { kind: "block", role: "contessa" });
        state = passWindow(engine, rng, state);
        const feeSpent = player(state, "A").coins === 2;
        const targetAlive = player(state, "B").influences.length === 2;
        return check(
          "EC5A",
          "Uncontested Contessa block does not refund the Assassinate fee",
          feeSpent && targetAlive,
          JSON.stringify({ feeSpent, targetAlive, aCoins: player(state, "A").coins, phase: state.phase.kind }),
        );
      },
    ),
    await runCase(
      "EC5B",
      "Proven Contessa block does not refund the Assassinate fee",
      () => {
        let state = setup(engine, {
          a: { coins: 5, influences: ["assassin", "duke"] },
          b: { coins: 2, influences: ["contessa", "ambassador"] },
          c: { coins: 2, influences: ["captain", "duke"] },
        });
        state = must(engine, rng, state, "A", { kind: "assassinate", target: "B" });
        state = passWindow(engine, rng, state);
        state = must(engine, rng, state, "B", { kind: "block", role: "contessa" });
        state = must(engine, rng, state, "A", { kind: "challenge" });
        state = must(engine, rng, state, "B", { kind: "prove", influenceIndex: 0 });
        state = revealIf(engine, rng, state, "A");
        const feeSpent = player(state, "A").coins === 2;
        const targetAlive = player(state, "B").influences.length === 2;
        const assassinLost = player(state, "A").influences.length === 1;
        return check(
          "EC5B",
          "Proven Contessa block does not refund the Assassinate fee",
          feeSpent && targetAlive && assassinLost,
          JSON.stringify({ feeSpent, targetAlive, assassinLost, aCoins: player(state, "A").coins }),
        );
      },
    ),
    await runCase(
      "EC6",
      "Successful challenge of Assassinate refunds the 3-coin fee",
      () => {
        let state = setup(engine, {
          a: { coins: 5, influences: ["duke", "captain"] },
          b: { coins: 2, influences: ["contessa", "ambassador"] },
          c: { coins: 2, influences: ["duke", "ambassador"] },
        });
        state = must(engine, rng, state, "A", { kind: "assassinate", target: "B" });
        const deducted = player(state, "A").coins === 2;
        state = must(engine, rng, state, "B", { kind: "challenge" });
        state = must(engine, rng, state, "A", { kind: "concede" });
        const refundedOnConcede = player(state, "A").coins === 5;
        state = revealIf(engine, rng, state, "A");
        const refunded = player(state, "A").coins === 5;
        const assassinLost = player(state, "A").influences.length === 1;
        const targetUntouched = player(state, "B").influences.length === 2;
        return check(
          "EC6",
          "Successful challenge of Assassinate refunds the 3-coin fee",
          deducted && refundedOnConcede && refunded && assassinLost && targetUntouched,
          JSON.stringify({ deducted, refundedOnConcede, refunded, assassinLost, targetUntouched, aCoins: player(state, "A").coins }),
        );
      },
    ),
  ];
}

function pathEndsWithConformance(file: string): boolean {
  return file.endsWith("conformance.ts") || file.endsWith("conformance.js");
}

const isMain = process.argv[1] !== undefined && pathEndsWithConformance(process.argv[1]);

if (isMain) {
  const results = await runConformance();
  let failed = 0;
  for (const result of results) {
    const mark = result.ok ? "PASS" : "FAIL";
    console.log(`${mark} ${result.id} ${result.title}`);
    if (!result.ok) {
      failed += 1;
      console.log(`  ${result.detail}`);
    }
  }
  console.log(`conformance ${results.length - failed}/${results.length} passed`);
  if (failed > 0) {
    process.exit(1);
  }
}
