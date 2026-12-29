import { expect, test } from "@playwright/test";
import { reachExchange, reachOneInfluenceExchange, waitForTable } from "./helpers.ts";

const surfaces = [
  { name: "desktop", width: 1440, height: 900 },
  { name: "mobile", width: 390, height: 844 },
];

for (const surface of surfaces) {
  test(`ambassador exchange keep and return on ${surface.name}`, async ({ page }) => {
    test.setTimeout(240_000);
    await page.setViewportSize({ width: surface.width, height: surface.height });
    await page.goto("/");
    await page.locator("#name").fill("Aamir");
    await page.locator("#solo-quick").click();
    await waitForTable(page);
    await reachExchange(page);

    const overlay = page.locator("#exchange");
    await expect(overlay).toBeVisible();
    await expect(page.locator("#exchange-return .exchange-card")).toHaveCount(2);
    await expect(page.locator("#exchange-prompt")).toContainText("Tap a card to keep it");
    await expect(page.locator("#exchange-count")).toHaveText(/Keeping \d of [12]/);
    await expect(page.locator("#exchange-keep .exchange-card")).toHaveCount(
      Number((await page.locator("#exchange-count").textContent())?.match(/of (\d)/)?.[1] ?? "0"),
    );
    await expect(page.locator("#exchange-return .exchange-card")).toHaveCount(2);
    await expect(page.locator("#exchange-keep .exchange-origin").first()).toHaveText("In hand");
    await expect(page.locator("#exchange-return .exchange-origin").first()).toHaveText("Drawn");
    await expect(page.locator("#hand")).toHaveCSS("visibility", "hidden");
    await expect(page.locator("#exchange-confirm")).toBeEnabled();
    await expect(page.locator("#exchange-confirm")).toHaveClass(/ready/);

    const keepCount = await page.locator("#exchange-keep .exchange-card").count();
    await page.locator("#exchange-keep .exchange-card").first().click();
    await expect(page.locator("#exchange-count")).toHaveText(`Keeping ${keepCount - 1} of ${keepCount}`);
    await expect(page.locator("#exchange-confirm")).toBeDisabled();
    await expect(page.locator("#exchange-confirm")).toHaveText("Keep 1 more");

    await page.locator("#exchange-return .exchange-card").first().click();
    await expect(page.locator("#exchange-count")).toHaveText(`Keeping ${keepCount} of ${keepCount}`);
    await expect(page.locator("#exchange-confirm")).toBeEnabled();

    const oldestKept = await page.locator("#exchange-keep .exchange-card").first().getAttribute("data-card-id");
    const incomingId = await page.locator("#exchange-return .exchange-card").first().getAttribute("data-card-id");
    await page.locator("#exchange-return .exchange-card").first().click();
    await expect(page.locator("#exchange-confirm")).toBeEnabled();
    await expect(page.locator("#exchange-keep .exchange-card").last()).toHaveAttribute(
      "data-card-id",
      incomingId ?? "",
    );
    await expect(page.locator("#exchange-return")).toContainText("Return");
    await expect(page.locator(`#exchange-return [data-card-id="${oldestKept}"]`)).toHaveCount(1);
    if (keepCount === 1) {
      await expect(page.locator("#exchange-keep .exchange-card").first()).not.toHaveAttribute(
        "data-card-id",
        oldestKept ?? "",
      );
    } else {
      await expect(page.locator("#exchange-keep .exchange-card")).toHaveCount(2);
      await expect(page.locator("#exchange-return .exchange-card")).toHaveCount(2);
      await expect(page.locator("#exchange-keep")).not.toContainText("Tap a kept card to swap.");
      await expect(page.locator("#exchange-prompt")).not.toHaveText("Tap a kept card to swap.");
    }

    await page.locator("#exchange-confirm").click();
    await expect(overlay).toBeHidden();
    await expect(page.locator("#hand .card")).toHaveCount(keepCount);
    await expect(page.locator("#hand")).toHaveCSS("visibility", "visible");
  });
}

test("one-influence ambassador exchange draws two and keeps one", async ({ page }) => {
  test.setTimeout(300_000);
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.goto("/");
  await page.locator("#name").fill("Aamir");
  await page.locator("#solo-quick").click();
  await waitForTable(page);
  await reachOneInfluenceExchange(page);

  await expect(page.locator("#exchange")).toBeVisible();
  await expect(page.locator("#exchange-return .exchange-card")).toHaveCount(2);
  await expect(page.locator("#exchange-prompt")).toHaveText(
    "Tap a card to keep it. The other cards return to the Court.",
  );
  await expect(page.locator("#exchange-count")).toHaveText("Keeping 1 of 1");
  await expect(page.locator("#exchange-keep .exchange-card")).toHaveCount(1);
  await expect(page.locator("#exchange-return .exchange-card")).toHaveCount(2);
  await expect(page.locator("#exchange-confirm")).toHaveText("Keep this card");
  await expect(page.locator("#exchange-confirm")).toBeEnabled();

  const originalId = await page.locator("#exchange-keep .exchange-card").first().getAttribute("data-card-id");
  const drawnId = await page.locator("#exchange-return .exchange-card").first().getAttribute("data-card-id");
  await page.locator("#exchange-return .exchange-card").first().click();
  await expect(page.locator("#exchange-keep .exchange-card").first()).toHaveAttribute("data-card-id", drawnId ?? "");
  await expect(page.locator("#exchange-keep .exchange-card").first()).not.toHaveAttribute(
    "data-card-id",
    originalId ?? "",
  );
  await expect(page.locator("#exchange-confirm")).toBeEnabled();

  await page.locator("#exchange-confirm").click();
  await expect(page.locator("#exchange")).toBeHidden();
  await expect(page.locator("#hand .card")).toHaveCount(1);
  await expect(page.locator("#self-revealed .card")).toHaveCount(1);
});
