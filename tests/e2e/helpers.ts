import { expect, type Page } from "@playwright/test";

export async function waitForTable(page: Page): Promise<void> {
  await expect(page.getByTestId("table")).toBeVisible();
}

export async function phaseOf(page: Page): Promise<string> {
  return (await page.getByTestId("table").getAttribute("data-phase")) ?? "";
}

export async function handRoles(page: Page): Promise<string[]> {
  return page.getByTestId("hand-card").evaluateAll((nodes) =>
    nodes.map((node) => (node as HTMLElement).dataset.role ?? node.textContent ?? ""),
  );
}

export async function clickKind(page: Page, kind: string): Promise<boolean> {
  const button = page.locator(`[data-testid="action"][data-kind="${kind}"]`).first();
  if ((await button.count()) === 0 || !(await button.isVisible())) {
    return false;
  }
  await button.click();
  return true;
}

export async function resolveOpenWindows(page: Page): Promise<void> {
  if (await clickKind(page, "prove")) return;
  if (await clickKind(page, "reveal")) return;
  if (await clickKind(page, "concede")) return;
  if (await page.getByTestId("exchange-confirm").isVisible()) {
    await page.getByTestId("exchange-confirm").click();
    return;
  }
  if (await clickKind(page, "pass")) return;
}

export async function playHumanTurn(page: Page): Promise<void> {
  const order = ["coup", "assassinate", "tax", "steal", "exchange", "foreignAid", "income"];
  for (const kind of order) {
    if (await clickKind(page, kind)) {
      return;
    }
  }
  await resolveOpenWindows(page);
}

export async function playUntilGameOver(page: Page, timeoutMs = 150_000): Promise<void> {
  const start = Date.now();
  while (Date.now() - start < timeoutMs) {
    if (await page.getByTestId("game-over").isVisible()) {
      return;
    }
    await playHumanTurn(page);
    await page.waitForTimeout(40);
  }
  throw new Error("solo game did not finish");
}

export async function waitForKind(page: Page, kind: string, timeoutMs = 20_000): Promise<void> {
  await expect(page.locator(`[data-testid="action"][data-kind="${kind}"]`).first()).toBeVisible({
    timeout: timeoutMs,
  });
}

export async function passIfAble(page: Page): Promise<void> {
  await clickKind(page, "pass");
}

export async function logText(page: Page): Promise<string> {
  return (await page.getByTestId("log").textContent()) ?? "";
}

type Box = { x: number; y: number; width: number; height: number };

function overlaps(a: Box, b: Box): boolean {
  const pad = 2;
  return !(
    a.x + a.width <= b.x + pad ||
    b.x + b.width <= a.x + pad ||
    a.y + a.height <= b.y + pad ||
    b.y + b.height <= a.y + pad
  );
}

export async function assertNoOverlap(page: Page, selectors: string[]): Promise<void> {
  const boxes: Array<{ selector: string; box: Box }> = [];
  for (const selector of selectors) {
    const locator = page.locator(selector);
    const count = await locator.count();
    for (let i = 0; i < count; i += 1) {
      const item = locator.nth(i);
      if (!(await item.isVisible())) {
        continue;
      }
      const box = await item.boundingBox();
      if (!box || box.width < 2 || box.height < 2) {
        continue;
      }
      boxes.push({ selector: `${selector}[${i}]`, box });
    }
  }
  for (let i = 0; i < boxes.length; i += 1) {
    for (let j = i + 1; j < boxes.length; j += 1) {
      const left = boxes[i];
      const right = boxes[j];
      if (!left || !right) {
        continue;
      }
      if (overlaps(left.box, right.box)) {
        throw new Error(`overlap between ${left.selector} and ${right.selector}`);
      }
    }
  }
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
  if (overflow > 2) {
    throw new Error(`horizontal overflow of ${overflow}px`);
  }
}
