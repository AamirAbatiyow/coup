import { expect, test } from "@playwright/test";
import { playUntilGameOver, waitForTable } from "./helpers.ts";

test("1-click solo quick-play reaches a winner and rematch", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByTestId("home")).toBeVisible();
  await page.getByTestId("name-input").fill("Aamir");
  await page.getByTestId("solo-quick").click();
  await waitForTable(page);
  await expect(page.getByTestId("your-cards")).toBeVisible();
  await expect(page.getByTestId("opponent")).toHaveCount(3);
  await expect(page.getByTestId("hand-card")).toHaveCount(2);

  await playUntilGameOver(page);
  await expect(page.getByTestId("game-over")).toBeVisible();
  await expect(page.getByTestId("winner-banner")).toContainText("wins");
  await expect(page.getByTestId("bluff-recap")).toBeVisible();

  await page.getByTestId("rematch").click();
  await expect(page.getByTestId("game-over")).toBeHidden();
  await waitForTable(page);
  await expect(page.getByTestId("hand-card")).toHaveCount(2);
});
