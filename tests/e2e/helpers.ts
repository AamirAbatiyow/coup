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

async function answerProve(page: Page): Promise<boolean> {
  const prompt = page.locator("#hand-prompt");
  if (!(await prompt.isVisible().catch(() => false))) return false;
  const text = (await prompt.textContent()) ?? "";
  if (!text.includes("Prove")) return false;
  const chain = (await page.locator("#stack-chain").textContent()) ?? "";
  const cards = page.locator("#hand .card.selectable");
  const count = await cards.count();
  for (let i = 0; i < count; i += 1) {
    const role = (await cards.nth(i).locator(".card-banner strong").textContent()) ?? "";
    if (role && chain.includes(role)) {
      await cards.nth(i).click({ timeout: 1500 });
      return true;
    }
  }
  return clickStack(page, "Concede");
}

export async function resolveOpenWindows(page: Page): Promise<void> {
  if (await answerProve(page)) return;
  if (await clickStack(page, "Prove")) return;
  if (await clickStack(page, "Concede")) return;
  if (await page.locator("#exchange-confirm").isVisible()) {
    await expect(page.locator("#exchange-confirm")).toBeEnabled();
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
  if (await answerProve(page)) return;
  if (!lost && (await clickStack(page, "Concede"))) return;
  if (await clickStack(page, "Prove")) return;
  if (await clickStack(page, "Concede")) return;
  if (await page.locator("#hand-prompt").isVisible()) {
    const prompt = (await page.locator("#hand-prompt").textContent()) ?? "";
    const ambassador = page.locator("#hand .card").filter({ hasText: "Ambassador" }).first();
    const other = page.locator("#hand .card").filter({ hasNotText: "Ambassador" }).first();
    const choice =
      prompt.includes("Prove") && (await ambassador.count()) > 0
        ? ambassador
        : prompt.includes("reveal") && (await other.count()) > 0
          ? other
          : page.locator("#hand .card").first();
    if ((await choice.count()) > 0) {
      await choice.click({ timeout: 1500 }).catch(() => {});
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
        await page.locator("#exchange-return .exchange-card").first().waitFor({ timeout: 4000 }).catch(() => {});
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
        await expect(page.locator("#exchange-confirm")).toBeEnabled();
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
