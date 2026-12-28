import { execFileSync } from "node:child_process";
import { mkdir, writeFile } from "node:fs/promises";
import { join, relative } from "node:path";
import { RULE_IDS, type CaptureRecord, type RuleId, type Scorecard } from "./types.js";

function gitMeta(): { branch: string; commit: string } {
  try {
    const branch = execFileSync("git", ["rev-parse", "--abbrev-ref", "HEAD"], {
      encoding: "utf8",
    }).trim();
    const commit = execFileSync("git", ["rev-parse", "--short", "HEAD"], {
      encoding: "utf8",
    }).trim();
    return { branch, commit };
  } catch {
    return { branch: "unknown", commit: "unknown" };
  }
}

export function buildScorecard(options: {
  baseUrl: string;
  captures: CaptureRecord[];
}): Scorecard {
  const findingsByRule = Object.fromEntries(RULE_IDS.map((rule) => [rule, 0])) as Record<
    RuleId,
    number
  >;
  for (const capture of options.captures) {
    for (const finding of capture.findings) {
      findingsByRule[finding.rule] += 1;
    }
  }
  const findingCount = Object.values(findingsByRule).reduce((sum, n) => sum + n, 0);
  return {
    tool: "visual-critic",
    version: 1,
    generatedAt: new Date().toISOString(),
    git: gitMeta(),
    baseUrl: options.baseUrl,
    captures: options.captures.map((capture) => ({
      ...capture,
      screenshot: relative(process.cwd(), capture.screenshot) || capture.screenshot,
    })),
    findingsByRule,
    findingCount,
    gate: findingCount === 0 ? "PASS" : "FAIL",
  };
}

export function renderScorecardMarkdown(scorecard: Scorecard): string {
  const lines: string[] = [
    "# Visual critic scorecard",
    "",
    `- Gate: **${scorecard.gate}**`,
    `- Findings: ${scorecard.findingCount}`,
    `- Branch: \`${scorecard.git.branch}\` @ \`${scorecard.git.commit}\``,
    `- Generated: ${scorecard.generatedAt}`,
    "",
    "## Rules",
    "",
    "| Rule | Count |",
    "| --- | ---: |",
  ];
  for (const rule of RULE_IDS) {
    lines.push(`| \`${rule}\` | ${scorecard.findingsByRule[rule]} |`);
  }
  lines.push("", "## Captures", "");
  for (const capture of scorecard.captures) {
    lines.push(
      `### ${capture.viewport} ${capture.width}x${capture.height} · ${capture.phase}`,
    );
    lines.push("");
    lines.push(`- Screenshot: \`${capture.screenshot}\``);
    lines.push(`- Findings: ${capture.findings.length}`);
    if (capture.findings.length === 0) {
      lines.push("- Clean");
    } else {
      for (const finding of capture.findings) {
        const where = finding.selector ? ` (${finding.selector})` : "";
        lines.push(`- \`${finding.rule}\`${where}: ${finding.message}`);
      }
    }
    lines.push("");
  }
  return `${lines.join("\n")}\n`;
}

export async function writeScorecard(
  artifactsDir: string,
  scorecard: Scorecard,
): Promise<{ jsonPath: string; markdownPath: string }> {
  await mkdir(artifactsDir, { recursive: true });
  const jsonPath = join(artifactsDir, "scorecard.json");
  const markdownPath = join(artifactsDir, "scorecard.md");
  await writeFile(jsonPath, `${JSON.stringify(scorecard, null, 2)}\n`);
  await writeFile(markdownPath, renderScorecardMarkdown(scorecard));
  return { jsonPath, markdownPath };
}
