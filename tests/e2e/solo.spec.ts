import { expect, test } from "@playwright/test";
import { playUntilGameOver, waitForTable } from "./helpers.ts";

test("solo quick-play reaches a winner, recap, and rematch", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator("#home")).toBeVisible();
  await page.locator("#name").fill("Aamir");
  await page.locator("#solo-quick").click();
  await waitForTable(page);
  await expect(page.locator("#hand .card")).toHaveCount(2);
  await expect(page.locator("#opponents")).toBeVisible();

  await playUntilGameOver(page);
  await expect(page.locator("#game-over")).toBeVisible();
  await expect(page.locator("#winner-line")).toContainText("wins");
  await expect(page.locator("#bluff-recap")).toBeVisible();

  await page.locator("#rematch").click();
  await expect(page.locator("#game-over")).toBeHidden();
  await waitForTable(page);
  await expect(page.locator("#hand .card")).toHaveCount(2);
});
