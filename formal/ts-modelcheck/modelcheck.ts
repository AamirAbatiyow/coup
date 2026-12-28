import * as fc from "fast-check";
import { loadEngineSut, type EngineSut } from "./engine-sut.ts";
import {
  craftedSetupArb,
  engineCommands,
  freshEngineSetup,
  setupEngine,
  stealBaitSetupArb,
  type EngineModel,
  type EngineReal,
} from "./engine-model.ts";
import {
  closeTable,
  freshServerSetup,
  serverCommands,
  type ServerModel,
  type ServerReal,
} from "./server-model.ts";
import { bootRealServer, type LiveServer } from "./server-real.ts";

type Stats = {
  engineRuns: number;
  engineSteps: number;
  setupRuns: number;
  setupSteps: number;
  serverRuns: number;
  serverSteps: number;
};

const stats: Stats = {
  engineRuns: 0,
  engineSteps: 0,
  setupRuns: 0,
  setupSteps: 0,
  serverRuns: 0,
  serverSteps: 0,
};

function envInt(name: string, fallback: number): number {
  const raw = process.env[name];
  if (raw === undefined || raw.length === 0) {
    return fallback;
  }
  const value = Number(raw);
  if (!Number.isInteger(value) || value <= 0) {
    throw new Error(`${name} must be a positive integer`);
  }
  return value;
}

function parseArgs(argv: readonly string[]): {
  skipServer: boolean;
  engineSrc: string | undefined;
} {
  return {
    skipServer: argv.includes("--skip-server") || process.env.FC_SKIP_SERVER === "1",
    engineSrc: process.env.COUP_ENGINE_SRC,
  };
}

async function runEngineSuite(engine: EngineSut, runs: number, maxCommands: number): Promise<void> {
  const dealArb = fc.record({
    playerCount: fc.integer({ min: 2, max: 6 }),
    seed: fc.integer({ min: 1, max: 1_000_000_000 }),
    cmds: fc.commands(engineCommands(), { maxCommands, size: "large" }),
  });

  await fc.assert(
    fc.property(dealArb, ({ playerCount, seed, cmds }) => {
      const setup = freshEngineSetup(engine, playerCount, seed);
      fc.modelRun(() => setup, cmds);
      stats.engineRuns += 1;
      stats.engineSteps += setup.real.steps;
    }),
    {
      numRuns: runs,
      endOnFailure: true,
      verbose: true,
    },
  );

  const setupArb = fc.record({
    setup: craftedSetupArb,
    seed: fc.integer({ min: 1, max: 1_000_000_000 }),
    cmds: fc.commands(engineCommands(), { maxCommands, size: "large" }),
  });

  await fc.assert(
    fc.property(setupArb, ({ setup, seed, cmds }) => {
      const table = setupEngine(engine, setup, seed);
      fc.modelRun(() => table, cmds);
      stats.setupRuns += 1;
      stats.setupSteps += table.real.steps;
    }),
    {
      numRuns: Math.max(40, Math.floor(runs / 4)),
      endOnFailure: true,
      verbose: true,
    },
  );

  const stealArb = fc.record({
    setup: stealBaitSetupArb,
    seed: fc.integer({ min: 1, max: 1_000_000_000 }),
    cmds: fc.commands(engineCommands(), { maxCommands, size: "large" }),
  });

  await fc.assert(
    fc.property(stealArb, ({ setup, seed, cmds }) => {
      const table = setupEngine(engine, setup, seed);
      fc.modelRun(() => table, cmds);
      stats.setupRuns += 1;
      stats.setupSteps += table.real.steps;
    }),
    {
      numRuns: Math.max(30, Math.floor(runs / 8)),
      endOnFailure: true,
      verbose: true,
    },
  );
}

async function runServerSuite(
  seed: number,
  runs: number,
  maxCommands: number,
): Promise<void> {
  const server: LiveServer = await bootRealServer(seed);
  let live: ServerReal | null = null;
  try {
    const arb = fc.record({
      playerCount: fc.integer({ min: 2, max: 6 }),
      cmds: fc.commands(serverCommands(), { maxCommands, size: "large" }),
    });
    await fc.assert(
      fc.asyncProperty(arb, async ({ playerCount, cmds }) => {
        if (live !== null) {
          closeTable(live);
          live = null;
        }
        const table = await freshServerSetup(server, playerCount, seed);
        live = table.real;
        await fc.asyncModelRun(() => table, cmds);
        stats.serverRuns += 1;
        stats.serverSteps += table.model.steps;
      }),
      {
        numRuns: runs,
        endOnFailure: true,
        verbose: true,
      },
    );
  } finally {
    if (live !== null) {
      closeTable(live);
    }
    await server.close();
  }
}

async function main(): Promise<void> {
  const args = parseArgs(process.argv.slice(2));
  const engineRuns = envInt("FC_ENGINE_RUNS", 1000);
  const engineCommandsMax = envInt("FC_ENGINE_COMMANDS", 40);
  const serverRuns = envInt("FC_SERVER_RUNS", 40);
  const serverCommandsMax = envInt("FC_SERVER_COMMANDS", 20);
  const serverSeed = envInt("FC_SERVER_SEED", 424242);

  const engine = await loadEngineSut(args.engineSrc);
  console.log(`FV14 engine SUT: ${engine.srcDir}`);
  await runEngineSuite(engine, engineRuns, engineCommandsMax);
  console.log(
    `engine modelRun: ${stats.engineRuns} deals / ${stats.engineSteps} steps; ${stats.setupRuns} crafted / ${stats.setupSteps} steps`,
  );

  if (!args.skipServer) {
    await runServerSuite(serverSeed, serverRuns, serverCommandsMax);
    console.log(
      `server modelRun: ${stats.serverRuns} rooms / ${stats.serverSteps} steps against live startServer`,
    );
  } else {
    console.log("server modelRun skipped");
  }

  const totalSteps =
    stats.engineSteps + stats.setupSteps + stats.serverSteps;
  console.log(`FV14 passed: ${totalSteps} checked transitions`);
}

main().catch((error: unknown) => {
  console.error(error);
  process.exitCode = 1;
});

export { main as runModelCheck };

// Keep Model types referenced for declaration completeness in this module graph.
export type { EngineModel, EngineReal, ServerModel, ServerReal };
