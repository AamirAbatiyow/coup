import { expect, type Page } from "@playwright/test";

export async function waitForTable(page: Page): Promise<void> {
  await expect(page.locator("#game")).toBeVisible();
  await expect(page.locator("#hand .card").first()).toBeVisible();
}

async function clickIfReady(locator: ReturnType<Page["locator"]>): Promise<boolean> {
  if ((await locator.count()) === 0 || !(await locator.isVisible()) || (await locator.isDisabled().catch(() => false))) {
    return false;
  }
  try {
    await locator.click({ timeout: 1500 });
    return true;
  } catch {
    return false;
  }
}

export async function clickAction(page: Page, kind: string): Promise<boolean> {
  return clickIfReady(page.locator(`#action-tray [data-action="${kind}"]`));
}

export async function clickStack(page: Page, label: string): Promise<boolean> {
  return clickIfReady(page.locator("#stack-actions button", { hasText: label }).first());
}

export async function resolveOpenWindows(page: Page): Promise<void> {
  if (await clickStack(page, "Prove")) return;
  if (await clickStack(page, "Concede")) return;
  if (await page.locator("#exchange-confirm").isVisible()) {
    await page.locator("#exchange-confirm").click();
    return;
  }
  if (await clickStack(page, "Pass")) return;
  const reveal = page.locator("#hand .card").first();
  if (await page.locator("#hand-prompt").isVisible() && (await reveal.count()) > 0) {
    await reveal.click();
  }
}

export async function playHumanTurn(page: Page): Promise<void> {
  const order = ["coup", "assassinate", "tax", "steal", "exchange", "foreignAid", "income"];
  for (const kind of order) {
    if (await clickAction(page, kind)) {
      if (await page.locator("#target-hint").isVisible()) {
        const rival = page.locator("#opponents .opponent.targetable").first();
        if ((await rival.count()) > 0) {
          await rival.click();
        }
      }
      return;
    }
  }
  await resolveOpenWindows(page);
}

async function playSafeTurn(page: Page): Promise<void> {
  if (await clickAction(page, "exchange")) return;
  for (const kind of ["income", "tax", "foreignAid", "steal"]) {
    if (await clickAction(page, kind)) {
      if (await page.locator("#target-hint").isVisible()) {
        const rival = page.locator("#opponents .opponent.targetable").first();
        if ((await rival.count()) > 0) {
          await rival.click({ timeout: 1500 }).catch(() => {});
        }
      }
      return;
    }
  }
  await resolveOpenWindows(page);
}

async function revealedCount(page: Page): Promise<number> {
  return page.locator("#self-revealed .card").count();
}

async function hiddenCount(page: Page): Promise<number> {
  return page.locator("#hand .card").count();
}

async function playTowardOneInfluence(page: Page): Promise<void> {
  const lost = (await revealedCount(page)) > 0 || (await hiddenCount(page)) === 1;
  if (!lost && (await clickStack(page, "Concede"))) return;
  if (await clickStack(page, "Prove")) return;
  if (await clickStack(page, "Concede")) return;
  if (await page.locator("#hand-prompt").isVisible()) {
    const card = page.locator("#hand .card").first();
    if ((await card.count()) > 0) {
      await card.click({ timeout: 1500 }).catch(() => {});
      return;
    }
  }
  if (lost && (await clickAction(page, "exchange"))) return;
  if (await clickStack(page, "Pass")) return;
  for (const kind of lost ? ["exchange", "income", "tax", "foreignAid"] : ["income", "tax", "foreignAid", "steal"]) {
    if (await clickAction(page, kind)) {
      if (await page.locator("#target-hint").isVisible()) {
        const rival = page.locator("#opponents .opponent.targetable").first();
        if ((await rival.count()) > 0) {
          await rival.click({ timeout: 1500 }).catch(() => {});
        }
      }
      return;
    }
  }
}

export async function reachOneInfluenceExchange(page: Page, timeoutMs = 120_000): Promise<void> {
  for (let attempt = 0; attempt < 6; attempt += 1) {
    if (attempt > 0) {
      await page.evaluate(() => localStorage.clear());
      await page.goto("/");
      await page.locator("#name").fill("Aamir");
      await page.locator("#solo-quick").click();
      await waitForTable(page);
    }
    const start = Date.now();
    while (Date.now() - start < timeoutMs) {
      if (await page.locator("#exchange").isVisible()) {
        const keepCount = await page.locator("#exchange-keep .exchange-card").count();
        if (keepCount === 1) return;
        await page.locator("#exchange-confirm").click();
        await page.locator("#exchange").waitFor({ state: "hidden", timeout: 8000 }).catch(() => {});
        continue;
      }
      if (await page.locator("#game-over").isVisible()) {
        break;
      }
      await playTowardOneInfluence(page);
      await page.waitForTimeout(50);
    }
  }
  throw new Error("did not reach a one-influence exchange");
}

export async function reachExchange(page: Page, timeoutMs = 90_000): Promise<void> {
  for (let attempt = 0; attempt < 4; attempt += 1) {
    if (attempt > 0) {
      await page.evaluate(() => localStorage.clear());
      await page.goto("/");
      await page.locator("#name").fill("Aamir");
      await page.locator("#solo-quick").click();
      await waitForTable(page);
    }
    const start = Date.now();
    while (Date.now() - start < timeoutMs) {
      if (await page.locator("#exchange").isVisible()) {
        return;
      }
      if (await page.locator("#game-over").isVisible()) {
        break;
      }
      await playSafeTurn(page);
      await page.waitForTimeout(50);
    }
  }
  throw new Error("did not reach exchange");
}

export async function playUntilGameOver(page: Page, timeoutMs = 150_000): Promise<void> {
  const start = Date.now();
  while (Date.now() - start < timeoutMs) {
    if (await page.locator("#game-over").isVisible()) {
      return;
    }
    await playHumanTurn(page);
    await page.waitForTimeout(50);
  }
  throw new Error("solo game did not finish");
}
