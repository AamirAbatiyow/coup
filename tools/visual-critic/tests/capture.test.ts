import { mkdtemp } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { chromium } from "playwright";
import { describe, expect, it } from "vitest";
import { captureViewport } from "../src/play.js";
import { bootCoupServer, waitForHealth } from "../src/server.js";
import { CAPTURE_PHASES } from "../src/constants.js";

describe("visual critic capture", () => {
  it("boots the server and captures every required desktop phase", async () => {
    const server = await bootCoupServer();
    await waitForHealth(server.url);
    const browser = await chromium.launch({ headless: true });
    const artifactsDir = await mkdtemp(join(tmpdir(), "visual-critic-"));
    try {
      const captures = await captureViewport({
        browser,
        baseUrl: server.url,
        viewport: "desktop",
        artifactsDir,
        timeoutMs: 50_000,
      });
      expect(captures.map((capture) => capture.phase)).toEqual(CAPTURE_PHASES);
      for (const capture of captures) {
        expect(capture.width).toBe(1280);
        expect(capture.height).toBe(800);
        expect(capture.metrics.viewportWidth).toBe(1280);
      }
    } finally {
      await browser.close();
      await server.close();
    }
  }, 70_000);
});
