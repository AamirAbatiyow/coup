import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium, type Browser, type Page } from "playwright";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { auditFixtureFile } from "../src/audit.js";
import { RULE_IDS } from "../src/types.js";

const fixtures = join(dirname(fileURLToPath(import.meta.url)), "../fixtures");

describe("visual critic auditor", () => {
  let browser: Browser;
  let page: Page;

  beforeAll(async () => {
    browser = await chromium.launch({ headless: true });
    page = await browser.newPage({ viewport: { width: 1280, height: 800 } });
  });

  afterAll(async () => {
    await browser.close();
  });

  it("flags every anti-AI-slop rule on the slop fixture", async () => {
    const result = await auditFixtureFile(page, join(fixtures, "slop.html"), {
      requireTableHierarchy: true,
    });
    const rules = new Set(result.findings.map((finding) => finding.rule));
    for (const rule of RULE_IDS) {
      expect(rules.has(rule), `expected slop fixture to trip ${rule}`).toBe(true);
    }
  });

  it("passes a first-person table fixture with readable contrast", async () => {
    const result = await auditFixtureFile(
      page,
      join(fixtures, "clean-table.html"),
      { requireTableHierarchy: true },
    );
    expect(result.findings).toEqual([]);
    expect(result.metrics.hasTableSurface).toBe(true);
    expect(result.metrics.opponentAboveSelf).toBe(true);
    expect(result.metrics.selfInLowerHalf).toBe(true);
  });
});
