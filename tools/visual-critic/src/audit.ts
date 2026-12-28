import { readFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import type { Page } from "playwright";
import {
  PILL_FAIL_THRESHOLD,
  WCAG_AA_LARGE,
  WCAG_AA_NORMAL,
} from "./constants.js";
import type { InPageAuditResult } from "./types.js";

const auditorSourcePath = join(
  dirname(fileURLToPath(import.meta.url)),
  "in-page-audit.js",
);

let auditorSource: string | undefined;

async function loadAuditorSource(): Promise<string> {
  if (!auditorSource) {
    auditorSource = await readFile(auditorSourcePath, "utf8");
  }
  return auditorSource;
}

export async function auditPageWithOptions(
  page: Page,
  options: { requireTableHierarchy: boolean },
): Promise<InPageAuditResult> {
  const source = await loadAuditorSource();
  const input = {
    requireTableHierarchy: options.requireTableHierarchy,
    pillFailThreshold: PILL_FAIL_THRESHOLD,
    contrastNormal: WCAG_AA_NORMAL,
    contrastLarge: WCAG_AA_LARGE,
  };
  return page.evaluate(
    ({ source: auditorSourceText, input: auditInput }) => {
      const run = new Function(
        `${auditorSourceText}\nreturn runInPageAudit;`,
      )() as (value: typeof auditInput) => InPageAuditResult;
      return run(auditInput);
    },
    { source, input },
  );
}

export async function auditFixtureFile(
  page: Page,
  filePath: string,
  options: { requireTableHierarchy: boolean },
): Promise<InPageAuditResult> {
  const html = await readFile(filePath, "utf8");
  await page.setContent(html, { waitUntil: "load" });
  return auditPageWithOptions(page, options);
}
