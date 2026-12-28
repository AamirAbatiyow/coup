#!/usr/bin/env node
import { resolve } from "node:path";
import { chromium } from "playwright";
import { DEFAULT_ARTIFACT_DIR, VIEWPORTS } from "./constants.js";
import { captureViewport } from "./play.js";
import { buildScorecard, writeScorecard } from "./scorecard.js";
import { bootCoupServer, waitForHealth } from "./server.js";
import type { ViewportName } from "./types.js";

function argValue(flag: string): string | undefined {
  const index = process.argv.indexOf(flag);
  if (index < 0) return undefined;
  return process.argv[index + 1];
}

function hasFlag(flag: string): boolean {
  return process.argv.includes(flag);
}

async function main(): Promise<void> {
  const artifactsDir = resolve(argValue("--out") ?? DEFAULT_ARTIFACT_DIR);
  const reportOnly = hasFlag("--report-only");
  const viewports: ViewportName[] = hasFlag("--desktop-only")
    ? ["desktop"]
    : hasFlag("--mobile-only")
      ? ["mobile"]
      : ["desktop", "mobile"];

  const booted = await bootCoupServer();
  await waitForHealth(booted.url);

  const browser = await chromium.launch({ headless: true });
  try {
    const captures = [];
    for (const viewport of viewports) {
      const spec = VIEWPORTS[viewport];
      console.log(
        `Capturing ${viewport} ${spec.width}x${spec.height} against ${booted.url}`,
      );
      const records = await captureViewport({
        browser,
        baseUrl: booted.url,
        viewport,
        artifactsDir,
      });
      captures.push(...records);
    }

    const scorecard = buildScorecard({ baseUrl: booted.url, captures });
    const written = await writeScorecard(artifactsDir, scorecard);
    console.log(`Gate: ${scorecard.gate}`);
    console.log(`Findings: ${scorecard.findingCount}`);
    for (const [rule, count] of Object.entries(scorecard.findingsByRule)) {
      console.log(`  ${rule}: ${count}`);
    }
    console.log(`Scorecard: ${written.markdownPath}`);
    if (scorecard.gate === "FAIL" && !reportOnly) {
      process.exitCode = 1;
    }
  } finally {
    await Promise.race([
      browser.close(),
      new Promise((resolve) => setTimeout(resolve, 3_000)),
    ]);
    await Promise.race([
      booted.close(),
      new Promise((resolve) => setTimeout(resolve, 3_000)),
    ]);
  }
}

main()
  .catch((error) => {
    console.error(error instanceof Error ? error.stack ?? error.message : error);
    process.exitCode = 1;
  })
  .finally(() => {
    process.exit(process.exitCode ?? 0);
  });
