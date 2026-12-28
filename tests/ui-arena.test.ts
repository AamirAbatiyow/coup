import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterEach, describe, expect, it } from "vitest";
import { createCoupServer } from "../src/server/index.js";
import {
  ACTION_BY_KEY,
  TARGET_KEYS,
  resolvePlayKey,
} from "../public/keymap.js";
import { PALETTE, ROLES } from "../public/roles.js";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");

function lin(channel: number): number {
  const c = channel / 255;
  return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
}

function luminance(hex: string): number {
  const h = hex.replace("#", "");
  const r = Number.parseInt(h.slice(0, 2), 16);
  const g = Number.parseInt(h.slice(2, 4), 16);
  const b = Number.parseInt(h.slice(4, 6), 16);
  return 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b);
}

function contrast(a: string, b: string): number {
  const L1 = luminance(a);
  const L2 = luminance(b);
  const lighter = Math.max(L1, L2);
  const darker = Math.min(L1, L2);
  return (lighter + 0.05) / (darker + 0.05);
}

function sampleGame(overrides: Record<string, unknown> = {}) {
  return {
    youId: "you",
    seed: null,
    turn: 1,
    treasury: 40,
    deckCount: 7,
    twoPlayerStartingCoinRule: false,
    events: [],
    players: [
      {
        id: "you",
        name: "You",
        coins: 2,
        alive: true,
        faceDownCount: 2,
        revealed: [],
        influence: ["Duke", "Contessa"],
      },
      {
        id: "a",
        name: "Asha",
        coins: 2,
        alive: true,
        faceDownCount: 2,
        revealed: [],
      },
      {
        id: "b",
        name: "Ben",
        coins: 3,
        alive: true,
        faceDownCount: 2,
        revealed: [],
      },
    ],
    phase: { type: "AwaitingAction", playerId: "you" },
    legal: [
      { type: "DeclareAction", action: { type: "Income" }, label: "Income (+1)" },
      { type: "DeclareAction", action: { type: "ForeignAid" }, label: "Foreign Aid (+2)" },
      {
        type: "DeclareAction",
        action: { type: "Coup", targetId: "a" },
        label: "Coup Asha (7)",
      },
      {
        type: "DeclareAction",
        action: { type: "Coup", targetId: "b" },
        label: "Coup Ben (7)",
      },
      { type: "DeclareAction", action: { type: "Tax" }, label: "Tax as Duke (+3)" },
      {
        type: "DeclareAction",
        action: { type: "Assassinate", targetId: "a" },
        label: "Assassinate Asha (3)",
      },
      {
        type: "DeclareAction",
        action: { type: "Assassinate", targetId: "b" },
        label: "Assassinate Ben (3)",
      },
      {
        type: "DeclareAction",
        action: { type: "Steal", targetId: "a" },
        label: "Steal from Asha",
      },
      {
        type: "DeclareAction",
        action: { type: "Steal", targetId: "b" },
        label: "Steal from Ben",
      },
      { type: "DeclareAction", action: { type: "Exchange" }, label: "Exchange as Ambassador" },
    ],
    ...overrides,
  };
}

describe("speed-play keymap", () => {
  it("maps keys 1-7 onto the seven Coup actions", () => {
    expect(ACTION_BY_KEY).toEqual({
      1: "Income",
      2: "ForeignAid",
      3: "Coup",
      4: "Tax",
      5: "Assassinate",
      6: "Steal",
      7: "Exchange",
    });
    const game = sampleGame();
    expect(resolvePlayKey(game, "1")).toMatchObject({
      kind: "command",
      choice: { action: { type: "Income" } },
    });
    expect(resolvePlayKey(game, "4")).toMatchObject({
      kind: "command",
      choice: { action: { type: "Tax" } },
    });
    expect(resolvePlayKey(game, "7")).toMatchObject({
      kind: "command",
      choice: { action: { type: "Exchange" } },
    });
  });

  it("arms targeting for Coup, Assassinate, and Steal, then accepts QWER T", () => {
    const game = sampleGame();
    expect(resolvePlayKey(game, "3")).toEqual({ kind: "target", actionType: "Coup" });
    expect(resolvePlayKey(game, "q", { targeting: "Coup" })).toMatchObject({
      kind: "command",
      choice: { action: { type: "Coup", targetId: "a" } },
    });
    expect(resolvePlayKey(game, "w", { targeting: "Steal" })).toMatchObject({
      kind: "command",
      choice: { action: { type: "Steal", targetId: "b" } },
    });
    expect(TARGET_KEYS).toEqual(["q", "w", "e", "r", "t"]);
  });

  it("auto-targets when only one living opponent remains", () => {
    const game = sampleGame({
      players: [
        sampleGame().players[0],
        sampleGame().players[1],
        { ...sampleGame().players[2], alive: false, faceDownCount: 0 },
      ],
      legal: [
        {
          type: "DeclareAction",
          action: { type: "Coup", targetId: "a" },
          label: "Coup Asha (7)",
        },
      ],
    });
    expect(resolvePlayKey(game, "3")).toMatchObject({
      kind: "command",
      choice: { action: { type: "Coup", targetId: "a" } },
    });
  });

  it("maps C, B, and P onto challenge, block, and pass", () => {
    const game = sampleGame({
      phase: {
        type: "AwaitingActionResponse",
        actorId: "a",
        action: { type: "Tax" },
        window: "challenge",
        waitingOn: ["you"],
        passed: [],
      },
      legal: [
        { type: "Challenge", label: "Challenge Duke" },
        { type: "Pass", label: "Pass" },
      ],
    });
    expect(resolvePlayKey(game, "c")).toMatchObject({
      kind: "command",
      choice: { type: "Challenge" },
    });
    expect(resolvePlayKey(game, "p")).toMatchObject({
      kind: "command",
      choice: { type: "Pass" },
    });

    const stealWindow = sampleGame({
      legal: [
        { type: "Block", claim: "Captain", label: "Block with Captain" },
        { type: "Block", claim: "Ambassador", label: "Block with Ambassador" },
        { type: "Pass", label: "Pass" },
      ],
    });
    expect(resolvePlayKey(stealWindow, "b")).toEqual({ kind: "blockPick" });
    expect(resolvePlayKey(stealWindow, "2", { blockPick: true })).toMatchObject({
      kind: "command",
      choice: { claim: "Ambassador" },
    });
  });
});

describe("colorblind-safe arena contract", () => {
  it("gives every role a unique shape, pattern, and AAA badge contrast", () => {
    const shapes = new Set<string>();
    const patterns = new Set<string>();
    for (const role of Object.values(ROLES)) {
      shapes.add(role.shape);
      patterns.add(role.pattern);
      expect(contrast(role.ink, role.fill)).toBeGreaterThanOrEqual(7);
    }
    expect(shapes.size).toBe(5);
    expect(patterns.size).toBe(5);
  });

  it("keeps table text at WCAG AAA against felt and void", () => {
    expect(contrast(PALETTE.paper, PALETTE.void)).toBeGreaterThanOrEqual(7);
    expect(contrast(PALETTE.paper, PALETTE.felt)).toBeGreaterThanOrEqual(7);
    expect(contrast(PALETTE.ink, PALETTE.paper)).toBeGreaterThanOrEqual(7);
    expect(contrast(PALETTE.ink, PALETTE.gold)).toBeGreaterThanOrEqual(7);
    expect(contrast(PALETTE.mute, PALETTE.void)).toBeGreaterThanOrEqual(7);
    expect(contrast(PALETTE.goldOnFelt, PALETTE.felt)).toBeGreaterThanOrEqual(7);
    expect(contrast(PALETTE.paper, PALETTE.danger)).toBeGreaterThanOrEqual(7);
  });

  it("ships a first-person arena without gradient or glow CSS", () => {
    const css = readFileSync(join(ROOT, "public/styles.css"), "utf8");
    const html = readFileSync(join(ROOT, "public/index.html"), "utf8");
    expect(html).toContain('id="opponents"');
    expect(html).toContain('id="action-rail"');
    expect(html).toContain("1 Income");
    expect(html).toContain("C challenge");
    expect(css).toContain("clip-path");
    expect(css).toContain("[hidden]");
    expect(css).not.toMatch(/linear-gradient|radial-gradient|conic-gradient/i);
    expect(css).not.toMatch(/backdrop-filter|filter:\s*blur|text-shadow/i);
    expect(css).not.toMatch(/box-shadow:[^;]*\d+px\s+\d+px\s+[1-9]\d*px/i);
  });
});

describe("arena static hosting", () => {
  let close: (() => Promise<void>) | undefined;

  afterEach(async () => {
    if (close) await close();
    close = undefined;
  });

  it("serves the arena document and modules", async () => {
    const server = createCoupServer({ botDelayMs: 5, responseTimeoutMs: 30_000 });
    await new Promise<void>((resolve) => {
      server.httpServer.listen(0, "127.0.0.1", () => resolve());
    });
    const address = server.httpServer.address();
    if (!address || typeof address === "string") {
      throw new Error("No port");
    }
    close = async () => {
      server.wss.close();
      server.httpServer.closeAllConnections();
      await new Promise<void>((resolve, reject) => {
        server.httpServer.close((err) => (err ? reject(err) : resolve()));
      });
    };

    const origin = `http://127.0.0.1:${address.port}`;
    const html = await fetch(`${origin}/`);
    expect(html.status).toBe(200);
    expect(await html.text()).toContain("First-person table");

    for (const path of ["/app.js", "/keymap.js", "/roles.js", "/marks.js", "/styles.css"]) {
      const res = await fetch(`${origin}${path}`);
      expect(res.status).toBe(200);
    }
  });
});
