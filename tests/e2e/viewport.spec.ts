import { expect, test } from "@playwright/test";
import { assertNoOverlap, waitForTable } from "./helpers.ts";

const surfaces = [
  { name: "desktop", width: 1440, height: 900 },
  { name: "mobile", width: 390, height: 844 },
];

for (const surface of surfaces) {
  test(`zero-overlap layout on ${surface.name} ${surface.width}x${surface.height}`, async ({
    page,
  }) => {
    await page.setViewportSize({ width: surface.width, height: surface.height });
    await page.goto("/");
    await expect(page.getByTestId("play-friends")).toBeVisible();
    await expect(page.getByTestId("solo-quick")).toBeVisible();
    await assertNoOverlap(page, [
      "[data-testid=play-friends]",
      "[data-testid=solo-quick]",
      "[data-testid=name-input]",
    ]);

    await page.getByTestId("solo-quick").click();
    await waitForTable(page);
    await expect(page.getByTestId("hand-card").first()).toBeVisible();
    await assertNoOverlap(page, [
      "[data-testid=opponents]",
      "[data-testid=your-cards]",
      "[data-testid=actions]",
      "[data-testid=response-bar]",
      ".topbar",
    ]);
  });
}
