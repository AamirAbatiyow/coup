import { expect, test, type Browser, type Page } from "@playwright/test";
import { clickAction, clickStack, resolveOpenWindows, waitForTable } from "./helpers.ts";

async function openGuest(browser: Browser, code: string): Promise<Page> {
  const context = await browser.newContext();
  const page = await context.newPage();
  await page.goto(`/?room=${code}`);
  await expect(page.locator("#room")).toHaveValue(code);
  await page.locator("#name").fill("Guest");
  await page.locator("#join").click();
  return page;
}

async function passIfAble(page: Page): Promise<void> {
  await clickStack(page, "Pass");
}

test("invite link, two seats, challenge or block, reconnect", async ({ browser, page }) => {
  await page.goto("/");
  await page.locator("#name").fill("Host");
  await page.locator("#create").click();
  await expect(page.locator("#lobby")).toBeVisible();
  const code = (await page.locator("#lobby-code").textContent())?.trim() ?? "";
  expect(code).toMatch(/^[A-Z]{4}$/);
  await expect(page.locator("#invite")).toContainText(`/?room=${code}`);

  const guest = await openGuest(browser, code);
  await expect(page.locator("#seat-list")).toContainText("Guest");
  await page.locator("#start-game").click();
  await waitForTable(page);
  await waitForTable(guest);

  const hostIncome = await clickAction(page, "income");
  if (!hostIncome) {
    await clickAction(guest, "tax");
  } else {
    await passIfAble(guest);
  }

  for (let i = 0; i < 16; i += 1) {
    await resolveOpenWindows(page);
    await resolveOpenWindows(guest);
    await passIfAble(page);
    await passIfAble(guest);
    if (await clickAction(page, "tax") || await clickAction(guest, "tax")) {
      break;
    }
    if (await clickAction(page, "income") || await clickAction(guest, "income")) {
      await passIfAble(page);
      await passIfAble(guest);
    }
    await page.waitForTimeout(40);
  }

  await page.reload();
  await waitForTable(page);
  await expect(page.locator("#hand .card").first()).toBeVisible();
  await guest.context().close();
});
