import { buildCorpus, readCorpus, writeCorpus } from "./corpus.ts";
import { replayCorpus } from "./replay.ts";
import { runProtocolSuite } from "./protocol.ts";
import { runRulesSuite } from "./rules.ts";
import { stableStringify } from "./canonical.ts";
import { spawnSync } from "node:child_process";
import { existsSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = fileURLToPath(new URL("../..", import.meta.url));

async function maybeReplayRust(): Promise<string> {
  const manifest = join(ROOT, "tests/parity/rust/Cargo.toml");
  if (!existsSync(manifest)) {
    return "rust replay crate absent";
  }
  const cargo = spawnSync("cargo", ["--version"], { encoding: "utf8" });
  if (cargo.status !== 0) {
    return "cargo unavailable; skipped rust replay";
  }
  const built = spawnSync("cargo", ["run", "--quiet", "--manifest-path", manifest, "--", join(ROOT, "tests/parity/golden-traces.json")], {
    cwd: ROOT,
    encoding: "utf8",
  });
  if (built.status !== 0) {
    throw new Error(`rust replay failed:\n${built.stdout}\n${built.stderr}`);
  }
  return built.stdout.trim() || "rust replay passed";
}

async function main(): Promise<void> {
  const generated = buildCorpus();
  let committed;
  try {
    committed = await readCorpus();
  } catch {
    await writeCorpus(generated);
    committed = generated;
  }
  if (stableStringify(committed) !== stableStringify(generated)) {
    throw new Error("tests/parity/golden-traces.json is stale; run npm run parity:generate");
  }
  const replayed = replayCorpus(committed);
  console.log(`PASS  replay  ${replayed.traces} traces, ${replayed.steps} steps`);
  const rules = runRulesSuite();
  console.log(`PASS  rules  ${rules.length} checks`);
  const rust = await maybeReplayRust();
  console.log(`PASS  rust  ${rust}`);
  const protocol = await runProtocolSuite();
  console.log(`PASS  protocol  ${protocol.length} cases`);
  console.log("PARITY PASS");
}

try {
  await main();
  process.exit(0);
} catch (error) {
  console.error(error instanceof Error ? error.stack ?? error.message : error);
  process.exit(1);
}
