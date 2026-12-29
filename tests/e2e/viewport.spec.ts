import { expect, test } from "@playwright/test";
import { waitForTable } from "./helpers.ts";

const surfaces = [
  { name: "desktop", width: 1440, height: 900 },
  { name: "mobile", width: 390, height: 844 },
];

for (const surface of surfaces) {
  test(`table layout on ${surface.name} ${surface.width}x${surface.height}`, async ({ page }) => {
    await page.setViewportSize({ width: surface.width, height: surface.height });
    await page.goto("/");
    await expect(page.locator("#create")).toBeVisible();
    await expect(page.locator("#solo-quick")).toBeVisible();
    await page.locator("#name").fill("Aamir");
    await page.locator("#solo-quick").click();
    await waitForTable(page);
    await expect(page.locator("#hand .card").first()).toBeVisible();
    const overflow = await page.evaluate(
      () => document.documentElement.scrollWidth - window.innerWidth,
    );
    expect(overflow).toBeLessThanOrEqual(2);
  });
}
