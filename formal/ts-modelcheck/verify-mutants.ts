import { spawn } from "node:child_process";
import { cp, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const ROOT = join(HERE, "../..");
const ENGINE_SRC = join(ROOT, "packages/coup-engine/src");

type Mutation = {
  readonly id: string;
  readonly file: string;
  readonly description: string;
  readonly apply: (source: string) => string;
};

function replaceOnce(source: string, search: string, replacement: string, id: string): string {
  if (!source.includes(search)) {
    throw new Error(`mutation ${id} could not find its target text`);
  }
  return source.replace(search, replacement);
}

const MUTATIONS: readonly Mutation[] = [
  {
    id: "M1-hidden-leak",
    file: "project.ts",
    description: "project every player's face-down influences as visible",
    apply: (source) =>
      replaceOnce(
        source,
        "influences: player.influences.map((card) => (own ? visibleCard(card) : hiddenCard())),",
        "influences: player.influences.map((card) => visibleCard(card)),",
        "M1-hidden-leak",
      ),
  },
  {
    id: "M2-must-coup",
    file: "apply.ts",
    description: "drop the mandatory Coup rule at 10 or more coins",
    apply: (source) =>
      replaceOnce(
        source,
        `  if (actor.coins >= MUST_COUP_COINS && command.kind !== "coup") {
    return error("mustCoup", "a player with 10 or more coins must Coup");
  }`,
        `  if (false && actor.coins >= MUST_COUP_COINS && command.kind !== "coup") {
    return error("mustCoup", "a player with 10 or more coins must Coup");
  }`,
        "M2-must-coup",
      ),
  },
  {
    id: "M3-steal-negative",
    file: "apply.ts",
    description: "steal a flat 2 coins even when the target has fewer",
    apply: (source) =>
      replaceOnce(
        source,
        "const amount = Math.min(2, target.coins);",
        "const amount = 2;",
        "M3-steal-negative",
      ),
  },
  {
    id: "M4-prove-card-loss",
    file: "apply.ts",
    description: "prove a claim without drawing a replacement card",
    apply: (source) =>
      replaceOnce(
        source,
        `  const returned = shuffle([...state.deck, card], rng);
  const drawn = drawCards(returned, 1);
  return {
    ...replacePlayer(state, {
      ...player,
      influences: [...influences, ...drawn.drawn],
    }),
    deck: drawn.deck,
  };`,
        `  const returned = shuffle([...state.deck, card], rng);
  return {
    ...replacePlayer(state, {
      ...player,
      influences: [...influences],
    }),
    deck: returned,
  };`,
        "M4-prove-card-loss",
      ),
  },
  {
    id: "M5-exchange-leak",
    file: "project.ts",
    description: "reveal Exchange draws to every viewer",
    apply: (source) =>
      replaceOnce(
        source,
        "drawn: phase.drawn.map(() => hiddenCard()),",
        "drawn: phase.drawn.map(visibleCard),",
        "M5-exchange-leak",
      ),
  },
];

type RunResult = {
  readonly code: number;
  readonly output: string;
};

function runModelCheck(env: NodeJS.ProcessEnv): Promise<RunResult> {
  return new Promise((resolve, reject) => {
    const child = spawn(
      process.execPath,
      ["--import", "tsx", join(HERE, "modelcheck.ts"), "--skip-server"],
      {
        cwd: ROOT,
        env: {
          ...process.env,
          ...env,
          FC_SKIP_SERVER: "1",
        },
        stdio: ["ignore", "pipe", "pipe"],
      },
    );
    let output = "";
    child.stdout.on("data", (chunk: Buffer) => {
      output += chunk.toString("utf8");
    });
    child.stderr.on("data", (chunk: Buffer) => {
      output += chunk.toString("utf8");
    });
    child.on("error", reject);
    child.on("close", (code) => {
      resolve({ code: code ?? 1, output });
    });
  });
}

function excerpt(output: string): string {
  const lines = output.trim().split("\n");
  return lines.slice(-40).join("\n");
}

async function main(): Promise<void> {
  const mutantRuns = process.env.FC_MUTANT_RUNS ?? "80";
  console.log("FV14 mutation proof: checking the real engine first");
  const real = await runModelCheck({
    FC_ENGINE_RUNS: process.env.FC_ENGINE_RUNS ?? "200",
    FC_ENGINE_COMMANDS: process.env.FC_ENGINE_COMMANDS ?? "36",
    COUP_ENGINE_SRC: ENGINE_SRC,
  });
  if (real.code !== 0) {
    console.error("REAL ENGINE FAILED the formal suite. Oracle was not weakened.");
    console.error(excerpt(real.output));
    process.exitCode = 1;
    return;
  }
  console.log("real engine passed");

  let caught = 0;
  for (const mutation of MUTATIONS) {
    const dir = await mkdtemp(join(tmpdir(), `coup-mutant-${mutation.id}-`));
    try {
      await cp(ENGINE_SRC, dir, { recursive: true });
      const target = join(dir, mutation.file);
      const original = await readFile(target, "utf8");
      const mutated = mutation.apply(original);
      if (mutated === original) {
        throw new Error(`mutation ${mutation.id} did not change ${mutation.file}`);
      }
      await writeFile(target, mutated, "utf8");
      console.log(`running mutant ${mutation.id}: ${mutation.description}`);
      const result = await runModelCheck({
        FC_ENGINE_RUNS: mutantRuns,
        FC_ENGINE_COMMANDS: "36",
        COUP_ENGINE_SRC: dir,
      });
      if (result.code === 0) {
        console.error(`MUTANT SURVIVED: ${mutation.id}`);
        console.error(excerpt(result.output));
        process.exitCode = 1;
        return;
      }
      caught += 1;
      console.log(`caught ${mutation.id} with shrunk counterexample:`);
      console.log(excerpt(result.output));
    } finally {
      await rm(dir, { recursive: true, force: true });
    }
  }

  if (caught !== MUTATIONS.length) {
    console.error(`caught ${caught}/${MUTATIONS.length} mutants`);
    process.exitCode = 1;
    return;
  }
  console.log(`mutation proof: caught ${caught}/${MUTATIONS.length}; real repo passed`);
}

main().catch((error: unknown) => {
  console.error(error);
  process.exitCode = 1;
});
