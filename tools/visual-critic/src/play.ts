import { mkdir } from "node:fs/promises";
import { join } from "node:path";
import type { Browser, Page } from "playwright";
import { auditPageWithOptions } from "./audit.js";
import { VIEWPORTS } from "./constants.js";
import type {
  CapturePhase,
  CaptureRecord,
  ViewportName,
} from "./types.js";

type Seen = Record<CapturePhase, boolean>;

function emptySeen(): Seen {
  return {
    lobby: false,
    "active-turn": false,
    "challenge-or-block": false,
    "influence-loss": false,
  };
}

async function bodyText(page: Page): Promise<string> {
  return page.locator("body").innerText();
}

async function hasLocalResponseChoice(page: Page): Promise<boolean> {
  const labels = (await visibleButtons(page)).map((button) => button.label.toLowerCase());
  return labels.some((label) =>
    /challenge|pass|block with/.test(label),
  );
}

async function detectPhase(page: Page): Promise<CapturePhase | "home" | "waiting" | "other"> {
  const lobby = page.locator("#lobby");
  const game = page.locator("#game");
  if ((await lobby.count()) && (await lobby.isVisible())) return "lobby";

  const text = await bodyText(page);
  if (/must lose influence|lose influence|reveal (duke|assassin|captain|ambassador|contessa)/i.test(text)) {
    return "influence-loss";
  }
  if (
    (/challenge window|block window|challenge or pass|blocks with/i.test(text) ||
      (await hasLocalResponseChoice(page))) &&
    (await hasLocalResponseChoice(page))
  ) {
    return "challenge-or-block";
  }
  if ((await game.count()) && (await game.isVisible())) {
    if (/to act|your turn|choose an action/i.test(text)) return "active-turn";
    return "waiting";
  }
  if (/create room/i.test(text)) return "home";
  return "other";
}

async function visibleButtons(page: Page): Promise<Array<{ index: number; label: string }>> {
  const buttons = page.locator("button:visible");
  const count = await buttons.count();
  const out: Array<{ index: number; label: string }> = [];
  for (let i = 0; i < count; i++) {
    const label = ((await buttons.nth(i).innerText()) || "").replace(/\s+/g, " ").trim();
    out.push({ index: i, label });
  }
  return out;
}

async function clickButtonMatching(page: Page, pattern: RegExp): Promise<boolean> {
  const buttons = page.locator("button:visible");
  const count = await buttons.count();
  for (let i = 0; i < count; i++) {
    const button = buttons.nth(i);
    if (await button.isDisabled()) continue;
    const label = ((await button.innerText()) || "").replace(/\s+/g, " ").trim();
    if (pattern.test(label)) {
      await button.click();
      return true;
    }
  }
  return false;
}

async function screenshotPhase(
  page: Page,
  artifactsDir: string,
  viewport: ViewportName,
  phase: CapturePhase,
): Promise<CaptureRecord> {
  const spec = VIEWPORTS[viewport];
  const filename = `${viewport}-${spec.width}x${spec.height}-${phase}.png`;
  const screenshot = join(artifactsDir, filename);
  await page.screenshot({ path: screenshot, fullPage: false });
  const audit = await auditPageWithOptions(page, {
    requireTableHierarchy: phase !== "lobby",
  });
  return {
    viewport,
    width: spec.width,
    height: spec.height,
    phase,
    screenshot,
    findings: audit.findings,
    metrics: audit.metrics,
  };
}

async function driveTowardMissingPhases(page: Page, seen: Seen): Promise<void> {
  const phase = await detectPhase(page);
  const buttons = await visibleButtons(page);

  if (phase === "influence-loss") {
    await clickButtonMatching(page, /reveal |lose /i);
    return;
  }

  if (phase === "challenge-or-block") {
    if (!seen["influence-loss"]) {
      if (await clickButtonMatching(page, /challenge/i)) return;
    }
    if (await clickButtonMatching(page, /^(\d+\.\s*)?pass$/i)) return;
    if (await clickButtonMatching(page, /pass/i)) return;
    return;
  }

  if (phase === "active-turn" || phase === "waiting") {
    if (!seen["challenge-or-block"]) {
      if (await clickButtonMatching(page, /tax/i)) return;
      if (await clickButtonMatching(page, /foreign aid/i)) return;
      if (await clickButtonMatching(page, /steal/i)) return;
      if (await clickButtonMatching(page, /exchange/i)) return;
      if (await clickButtonMatching(page, /assassinate/i)) return;
    }
    if (!seen["influence-loss"]) {
      if (await clickButtonMatching(page, /coup/i)) return;
      if (await clickButtonMatching(page, /assassinate/i)) return;
      if (await clickButtonMatching(page, /tax/i)) return;
    }
    if (await clickButtonMatching(page, /income/i)) return;
    if (await clickButtonMatching(page, /keep /i)) return;
    const confirm = buttons.find((b) => /confirm exchange/i.test(b.label));
    if (confirm) {
      await clickButtonMatching(page, /confirm exchange/i);
      return;
    }
  }
}

export async function captureViewport(options: {
  browser: Browser;
  baseUrl: string;
  viewport: ViewportName;
  artifactsDir: string;
  timeoutMs?: number;
}): Promise<CaptureRecord[]> {
  const spec = VIEWPORTS[options.viewport];
  const context = await options.browser.newContext({
    viewport: { width: spec.width, height: spec.height },
    isMobile: spec.isMobile,
    hasTouch: spec.isMobile,
    deviceScaleFactor: 1,
  });
  const page = await context.newPage();
  const captures: CaptureRecord[] = [];
  const seen = emptySeen();
  const timeoutMs = options.timeoutMs ?? 50_000;

  try {
    await mkdir(options.artifactsDir, { recursive: true });
    await page.goto(options.baseUrl, { waitUntil: "domcontentloaded" });
    await page.getByLabel(/display name/i).fill(`Critic ${options.viewport}`);
    await page.getByRole("button", { name: /create room/i }).click();
    await page.locator("#lobby").waitFor({ state: "visible", timeout: 8_000 });
    await page.getByRole("button", { name: /add bot/i }).click();
    await page.getByText(/bot 1/i).waitFor({ timeout: 8_000 });

    captures.push(
      await screenshotPhase(page, options.artifactsDir, options.viewport, "lobby"),
    );
    seen.lobby = true;

    await page.getByRole("button", { name: /start game/i }).click();
    await page.locator("#game").waitFor({ state: "visible", timeout: 8_000 });

    const started = Date.now();
    while (Date.now() - started < timeoutMs) {
      const phase = await detectPhase(page);
      if (
        (phase === "lobby" ||
          phase === "active-turn" ||
          phase === "challenge-or-block" ||
          phase === "influence-loss") &&
        !seen[phase]
      ) {
        captures.push(
          await screenshotPhase(
            page,
            options.artifactsDir,
            options.viewport,
            phase,
          ),
        );
        seen[phase] = true;
      }

      if (
        seen.lobby &&
        seen["active-turn"] &&
        seen["challenge-or-block"] &&
        seen["influence-loss"]
      ) {
        return captures;
      }

      await driveTowardMissingPhases(page, seen);
      await page.waitForTimeout(70);
    }

    const missing = (Object.keys(seen) as CapturePhase[]).filter((phase) => !seen[phase]);
    throw new Error(
      `Timed out capturing ${options.viewport} phases. Missing: ${missing.join(", ")}`,
    );
  } finally {
    await context.close();
  }
}
