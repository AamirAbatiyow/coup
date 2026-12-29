import { expect, type Page } from "@playwright/test";

export async function waitForTable(page: Page): Promise<void> {
  await expect(page.locator("#game")).toBeVisible();
  await expect(page.locator("#hand .card").first()).toBeVisible();
}

export async function clickAction(page: Page, kind: string): Promise<boolean> {
  const button = page.locator(`#action-tray [data-action="${kind}"]`);
  if ((await button.count()) === 0 || !(await button.isVisible()) || (await button.isDisabled())) {
    return false;
  }
  await button.click();
  return true;
}

export async function clickStack(page: Page, label: string): Promise<boolean> {
  const button = page.locator("#stack-actions button", { hasText: label }).first();
  if ((await button.count()) === 0 || !(await button.isVisible())) {
    return false;
  }
  await button.click();
  return true;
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
