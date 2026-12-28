import { expect, test, type Page } from "@playwright/test";
import {
  clickKind,
  handRoles,
  logText,
  passIfAble,
  waitForKind,
  waitForTable,
} from "./helpers.ts";

async function currentActor(host: Page, guest: Page): Promise<Page> {
  if ((await host.locator('[data-testid="action"][data-kind="income"]').count()) > 0) {
    return host;
  }
  return guest;
}

async function otherPlayer(actor: Page, host: Page, guest: Page): Promise<Page> {
  return actor === host ? guest : host;
}

async function settle(host: Page, guest: Page): Promise<void> {
  for (let i = 0; i < 12; i += 1) {
    await passIfAble(host);
    await passIfAble(guest);
    await clickKind(host, "prove");
    await clickKind(guest, "prove");
    await clickKind(host, "reveal");
    await clickKind(guest, "reveal");
    await clickKind(host, "concede");
    await clickKind(guest, "concede");
    if (await host.getByTestId("exchange-confirm").isVisible()) {
      await host.getByTestId("exchange-confirm").click();
    }
    if (await guest.getByTestId("exchange-confirm").isVisible()) {
      await guest.getByTestId("exchange-confirm").click();
    }
    const hostIncome = await host.locator('[data-testid="action"][data-kind="income"]').count();
    const guestIncome = await guest.locator('[data-testid="action"][data-kind="income"]').count();
    if (hostIncome + guestIncome > 0) {
      return;
    }
    await host.waitForTimeout(50);
  }
}

test("friend invite, synced turns, challenge, block, exchange, and refresh reconnect", async ({
  browser,
}) => {
  const hostContext = await browser.newContext();
  const guestContext = await browser.newContext();
  const host = await hostContext.newPage();
  const guest = await guestContext.newPage();

  await host.goto("/");
  await host.getByTestId("name-input").fill("Host");
  await host.getByTestId("play-friends").click();
  await expect(host.getByTestId("lobby")).toBeVisible();
  const code = (await host.getByTestId("room-code-display").textContent())?.trim() ?? "";
  expect(code).toMatch(/^[A-Z]{4}$/);
  const invite = await host.getByTestId("invite-link").getAttribute("href");
  expect(invite).toContain(`/?room=${code}`);
  await host.getByTestId("copy-invite").click();
  await expect(host.getByText("Invite link copied.")).toBeVisible();

  await guest.goto(`/?room=${code}`);
  await expect(guest.getByTestId("invite-code")).toHaveText(code);
  await guest.getByTestId("name-input").fill("Guest");
  await guest.getByTestId("join-room").click();
  await expect(guest.getByTestId("lobby")).toBeVisible();
  await expect(host.getByTestId("seat-list")).toContainText("Guest");

  await host.getByTestId("start-game").click();
  await waitForTable(host);
  await waitForTable(guest);

  const actor = await currentActor(host, guest);
  const waiter = await otherPlayer(actor, host, guest);
  await clickKind(actor, "income");
  await expect(waiter.getByTestId("log")).toContainText("Income");
  await settle(host, guest);

  const taxActor = await currentActor(host, guest);
  const challenger = await otherPlayer(taxActor, host, guest);
  await waitForKind(taxActor, "tax");
  await clickKind(taxActor, "tax");
  await waitForKind(challenger, "challenge");
  await clickKind(challenger, "challenge");
  await expect(host.getByTestId("log")).toContainText("challenges");
  await settle(host, guest);

  const aidActor = await currentActor(host, guest);
  const blocker = await otherPlayer(aidActor, host, guest);
  await waitForKind(aidActor, "foreignAid");
  await clickKind(aidActor, "foreignAid");
  await waitForKind(blocker, "block");
  await clickKind(blocker, "block");
  await expect(host.getByTestId("log")).toContainText("blocks");
  await settle(host, guest);

  const exchangeActor = await currentActor(host, guest);
  const exchangeWaiter = await otherPlayer(exchangeActor, host, guest);
  await waitForKind(exchangeActor, "exchange");
  await clickKind(exchangeActor, "exchange");
  await passIfAble(exchangeWaiter);
  await expect(exchangeActor.getByTestId("exchange")).toBeVisible();
  await exchangeActor.getByTestId("exchange-confirm").click();
  await expect(host.getByTestId("log")).toContainText("exchanges");

  const before = await handRoles(host);
  expect(before.length).toBeGreaterThan(0);
  await host.reload();
  await waitForTable(host);
  await expect(host.getByTestId("hand-card")).toHaveCount(before.length);
  expect(await handRoles(host)).toEqual(before);
  expect(await logText(host)).toContain("Income");

  await hostContext.close();
  await guestContext.close();
});
