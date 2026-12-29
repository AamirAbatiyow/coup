import { expect, test, type Browser, type Page } from "@playwright/test";
import { clickAction, clickStack, waitForTable } from "./helpers.ts";

async function openGuest(browser: Browser, code: string): Promise<Page> {
  const context = await browser.newContext();
  const page = await context.newPage();
  await page.goto(`/?room=${code}`);
  await expect(page.locator("#room")).toHaveValue(code);
  await page.locator("#name").fill("Guest");
  await page.locator("#join").click();
  return page;
}

async function handRoles(page: Page): Promise<string[]> {
  return page.locator("#hand .card-banner strong").allTextContents();
}

async function passIfAble(page: Page): Promise<void> {
  await clickStack(page, "Pass");
}

async function proveIfAble(page: Page): Promise<boolean> {
  const prove = page.locator("#stack-actions button", { hasText: "Prove" }).first();
  if ((await prove.count()) === 0 || !(await prove.isVisible())) {
    const prompt = (await page.locator("#hand-prompt").textContent().catch(() => "")) ?? "";
    const card = page.locator("#hand .card.selectable").first();
    if ((await card.count()) > 0 && prompt.includes("Prove")) {
      await card.click({ timeout: 1500 }).catch(() => {});
      return true;
    }
    return false;
  }
  await prove.click({ timeout: 1500 });
  return true;
}

test("prove shuffles the shown card back into the Court for both seats", async ({
  browser,
  page,
}) => {
  await page.goto("/");
  await page.locator("#name").fill("Host");
  await page.locator("#create").click();
  await expect(page.locator("#lobby")).toBeVisible();
  const code = (await page.locator("#lobby-code").textContent())?.trim() ?? "";
  const guest = await openGuest(browser, code);
  await expect(page.locator("#seat-list")).toContainText("Guest");
  await page.locator("#start-game").click();
  await waitForTable(page);
  await waitForTable(guest);

  const start = Date.now();
  let sawProve = false;
  while (Date.now() - start < 120_000) {
    if (await proveIfAble(page) || await proveIfAble(guest)) {
      sawProve = true;
      break;
    }
    if (await clickStack(page, "Challenge") || await clickStack(guest, "Challenge")) {
      await page.waitForTimeout(40);
      continue;
    }
    await passIfAble(page);
    await passIfAble(guest);
    if (await page.locator("#hand-prompt").isVisible()) {
      await page.locator("#hand .card").first().click({ timeout: 1500 }).catch(() => {});
    }
    if (await guest.locator("#hand-prompt").isVisible()) {
      await guest.locator("#hand .card").first().click({ timeout: 1500 }).catch(() => {});
    }

    const hostTurn = await page.locator("#action-tray [data-action]").first().isVisible().catch(() => false);
    const actor = hostTurn ? page : guest;
    const other = hostTurn ? guest : page;
    if (Number(await actor.locator("#self-coins").textContent()) >= 10) {
      if (await clickAction(actor, "coup")) {
        await actor.locator("#opponents .opponent.targetable").first().click({ timeout: 1500 }).catch(() => {});
      }
      continue;
    }
    const roles = await handRoles(actor);
    const claim =
      (roles.includes("Duke") && "tax") ||
      (roles.includes("Ambassador") && "exchange") ||
      (roles.includes("Captain") && "steal") ||
      (roles.includes("Assassin") && "assassinate") ||
      null;
    if (claim && (await clickAction(actor, claim))) {
      if (claim === "steal" || claim === "assassinate") {
        const rival = actor.locator("#opponents .opponent.targetable").first();
        if ((await rival.count()) > 0) await rival.click({ timeout: 1500 }).catch(() => {});
      }
      await other.locator("#stack-actions button", { hasText: "Challenge" }).waitFor({ timeout: 2000 }).catch(() => {});
      await clickStack(other, "Challenge");
      continue;
    }
    if (await clickAction(actor, "income") || await clickAction(actor, "foreignAid")) {
      await passIfAble(other);
    }
    await page.waitForTimeout(40);
  }

  expect(sawProve).toBeTruthy();
  let prover = page;
  let heldSeatCount = 0;
  await expect
    .poll(async () => {
      const hostEmpty = await page.locator("#hand .card.slot-empty").count();
      const guestEmpty = await guest.locator("#hand .card.slot-empty").count();
      if (!hostEmpty && !guestEmpty) return 0;
      prover = hostEmpty ? page : guest;
      const observerPage = prover === page ? guest : page;
      heldSeatCount = await observerPage
        .locator("#opponents .opponent .opp-cards .card:not(.revealed-loss)")
        .count();
      return hostEmpty + guestEmpty;
    }, { timeout: 4000 })
    .toBe(1);
  const observer = prover === page ? guest : page;
  const observerSeatCards = observer.locator("#opponents .opponent .opp-cards .card:not(.revealed-loss)");
  await expect(page.locator("#table-cue")).toContainText("Replacement dealt.");
  await expect(guest.locator("#table-cue")).toContainText("Replacement dealt.");
  await assertCueClear(prover);
  await assertCueClear(observer);
  await prover.setViewportSize({ width: 390, height: 844 });
  await observer.setViewportSize({ width: 390, height: 844 });
  if (await prover.locator("#table-cue").isVisible()) await assertCueClear(prover);
  if (await observer.locator("#table-cue").isVisible()) await assertCueClear(observer);
  await expect(prover.locator("#hand .card.slot-empty")).toHaveCount(0, { timeout: 4000 });
  await expect(observerSeatCards).toHaveCount(heldSeatCount + 1);
  await guest.context().close();
});

async function assertCueClear(page: Page): Promise<void> {
  const cue = page.locator("#table-cue");
  await expect(cue).toBeVisible();
  const overlap = await page.evaluate(() => {
    const cueBox = document.getElementById("table-cue")?.getBoundingClientRect();
    if (!cueBox) return true;
    const blockers = Array.from(
      document.querySelectorAll("#hand .card:not(.slot-empty), #court-flight .court-flyer, #court-stack, #opponents .card"),
    );
    return blockers.some((node) => {
      const box = node.getBoundingClientRect();
      return !(
        cueBox.right <= box.left ||
        box.right <= cueBox.left ||
        cueBox.bottom <= box.top ||
        box.bottom <= cueBox.top
      );
    });
  });
  expect(overlap).toBeFalsy();
}

test("ambassador exchange draws and returns Court cards for both seats", async ({
  browser,
  page,
}) => {
  test.setTimeout(180_000);
  await page.goto("/");
  await page.locator("#name").fill("Host");
  await page.locator("#create").click();
  await expect(page.locator("#lobby")).toBeVisible();
  const code = (await page.locator("#lobby-code").textContent())?.trim() ?? "";
  const guest = await openGuest(browser, code);
  await expect(page.locator("#seat-list")).toContainText("Guest");
  await page.locator("#start-game").click();
  await waitForTable(page);
  await waitForTable(guest);

  const start = Date.now();
  let exchanged = false;
  while (Date.now() - start < 120_000) {
    await passIfAble(page);
    await passIfAble(guest);
    if (await proveIfAble(page) || await proveIfAble(guest)) {
      await page.waitForTimeout(40);
      continue;
    }
    if (await page.locator("#hand-prompt").isVisible()) {
      await page.locator("#hand .card").first().click({ timeout: 1500 }).catch(() => {});
    }
    if (await guest.locator("#hand-prompt").isVisible()) {
      await guest.locator("#hand .card").first().click({ timeout: 1500 }).catch(() => {});
    }
    if (await page.locator("#exchange").isVisible() || await guest.locator("#exchange").isVisible()) {
      const actor = (await page.locator("#exchange").isVisible()) ? page : guest;
      const observer = actor === page ? guest : page;
      await expect(observer.locator("#table-cue")).toContainText("drew 2 cards", { timeout: 4000 });
      if (await actor.locator("#court-flight .court-flyer").count()) {
        await expect(actor.locator("#exchange .exchange-origin", { hasText: "Drawn" })).toHaveCount(0);
      }
      await expect(actor.locator("#exchange-return .exchange-card")).toHaveCount(2);
      await expect(actor.locator("#exchange-confirm")).toBeEnabled();
      await actor.locator("#exchange-confirm").click();
      await expect(observer.locator("#table-cue")).toContainText("returned 2 cards", { timeout: 4000 });
      await expect(actor.locator("#exchange")).toBeHidden();
      exchanged = true;
      break;
    }
    const hostTurn = await page.locator("#action-tray [data-action]").first().isVisible().catch(() => false);
    const actor = hostTurn ? page : guest;
    const other = hostTurn ? guest : page;
    if (Number(await actor.locator("#self-coins").textContent()) >= 10) {
      if (await clickAction(actor, "coup")) {
        await actor.locator("#opponents .opponent.targetable").first().click({ timeout: 1500 }).catch(() => {});
      }
      continue;
    }
    if (await clickAction(actor, "exchange")) {
      await other.locator("#stack-actions button", { hasText: "Pass" }).waitFor({ timeout: 2000 }).catch(() => {});
      await passIfAble(other);
      continue;
    }
    if (await clickAction(actor, "income")) {
      await passIfAble(other);
    }
    await page.waitForTimeout(40);
  }

  expect(exchanged).toBeTruthy();
  await guest.context().close();
});
