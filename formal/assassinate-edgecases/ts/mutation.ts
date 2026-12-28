import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { runConformance } from "./conformance.js";

type Mutation = {
  id: string;
  title: string;
  apply: (source: string) => string;
  expectFail: string[];
};

function replaceOnce(source: string, from: string, to: string, label: string): string {
  if (!source.includes(from)) {
    throw new Error(`mutation ${label} could not find target snippet`);
  }
  return source.replace(from, to);
}

const mutations: Mutation[] = [
  {
    id: "M1",
    title: "Do not refund Assassinate after a successful challenge",
    apply: (source) =>
      replaceOnce(
        source,
        `function refundAssassinate(state: GameState, actor: PlayerId, action: Action): GameState {
  if (action.kind !== "assassinate") {
    return state;
  }
  return {
    ...addCoins(state, actor, ASSASSINATE_COST),
    treasury: state.treasury - ASSASSINATE_COST,
  };
}`,
        `function refundAssassinate(state: GameState, _actor: PlayerId, _action: Action): GameState {
  return state;
}`,
        "M1",
      ),
    expectFail: ["EC6"],
  },
  {
    id: "M2",
    title: "Refund Assassinate when Contessa blocks",
    apply: (source) =>
      replaceOnce(
        source,
        `    case "blockSucceeded":
      return endTurn(state);`,
        `    case "blockSucceeded":
      return endTurn(refundAssassinate(state, state.actor, { kind: "assassinate", target: state.actor }));`,
        "M2-blockSucceeded",
      ).replace(
        `  const pending = otherLivingIds(state, playerId);
  if (pending.length === 0) {
    return ok(endTurn(state));
  }`,
        `  const pending = otherLivingIds(state, playerId);
  if (pending.length === 0) {
    return ok(endTurn(refundAssassinate(state, phase.actor, phase.action)));
  }`,
      ).replace(
        `    return ok(endTurn(state));
  }
  return error("wrongPhase", "pass is only legal in a challenge or block window");`,
        `    return ok(endTurn(refundAssassinate(state, phase.actor, phase.action)));
  }
  return error("wrongPhase", "pass is only legal in a challenge or block window");`,
      ),
    expectFail: ["EC5A", "EC5B"],
  },
  {
    id: "M3",
    title: "Prompt a dead player to lose influence",
    apply: (source) =>
      replaceOnce(
        source,
        `  if (player.influences.length === 1) {
    const next = revealInfluence(state, playerId, 0);
    const afterWin = livingWinner(next);
    if (afterWin !== undefined) {
      return { ...next, phase: { kind: "gameOver", winner: afterWin } };
    }
    return runContinuation(next, then);
  }`,
        `  if (player.influences.length === 1) {
    const next = revealInfluence(state, playerId, 0);
    return {
      ...next,
      phase: {
        kind: "awaitLoseInfluence",
        actor: next.actor,
        player: playerId,
        then,
      },
    };
  }`,
        "M3",
      ),
    expectFail: ["EC2", "EC4B"],
  },
  {
    id: "M4",
    title: "Skip the assassination hit after a failed Contessa challenge",
    apply: (source) =>
      replaceOnce(
        source,
        `    case "afterFailedBlockChallenge":
      return resolveAction(state, then.actor, then.action);`,
        `    case "afterFailedBlockChallenge":
      return endTurn(state);`,
        "M4",
      ),
    expectFail: ["EC4A"],
  },
  {
    id: "M5",
    title: "Skip the Contessa window after a third-party failed challenge",
    apply: (source) =>
      replaceOnce(
        source,
        `    case "openBlockOrResolve":
      return openBlockOrResolve(state, then.actor, then.action);`,
        `    case "openBlockOrResolve":
      return resolveAction(state, then.actor, then.action);`,
        "M5",
      ),
    expectFail: ["EC3"],
  },
];

function repoRoot(): string {
  return path.resolve(path.dirname(new URL(import.meta.url).pathname), "../../..");
}

export async function runMutations(): Promise<void> {
  const root = repoRoot();
  const engineSrc = path.join(root, "packages/coup-engine");
  const original = readFileSync(path.join(engineSrc, "src/apply.ts"), "utf8");
  let undetected = 0;

  for (const mutation of mutations) {
    const work = mkdtempSync(path.join(tmpdir(), `coup-mut-${mutation.id}-`));
    try {
      const copy = path.join(work, "coup-engine");
      mkdirSync(copy, { recursive: true });
      cpSync(path.join(engineSrc, "src"), path.join(copy, "src"), { recursive: true });
      const mutated = mutation.apply(original);
      if (mutated === original) {
        throw new Error(`${mutation.id} produced no source change`);
      }
      writeFileSync(path.join(copy, "src/apply.ts"), mutated);
      const results = await runConformance(path.join(copy, "src"));
      const failedIds = results.filter((result) => !result.ok).map((result) => result.id);
      const missed = mutation.expectFail.filter((id) => !failedIds.includes(id));
      if (failedIds.length === 0 || missed.length > 0) {
        undetected += 1;
        console.log(`MISS ${mutation.id} ${mutation.title}`);
        console.log(`  expected failures ${mutation.expectFail.join(", ")}; got ${failedIds.join(", ") || "none"}`);
      } else {
        console.log(`CATCH ${mutation.id} ${mutation.title} -> failed ${failedIds.join(", ")}`);
      }
    } finally {
      rmSync(work, { recursive: true, force: true });
    }
  }

  if (undetected > 0) {
    throw new Error(`${undetected} mutation(s) were not caught by the conformance suite`);
  }
  console.log(`mutation ${mutations.length}/${mutations.length} caught`);
}

const isMain = process.argv[1] !== undefined &&
  (process.argv[1].endsWith("mutation.ts") || process.argv[1].endsWith("mutation.js"));

if (isMain) {
  await runMutations();
}
