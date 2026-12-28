import { readFile } from "node:fs/promises";
import { describe, expect, it } from "vitest";
import { createCoupServer } from "../src/server/index.js";

describe("first-person arena shell", () => {
  it("serves the duel layout landmarks and local fonts", async () => {
    const html = await readFile(new URL("../public/index.html", import.meta.url), "utf8");
    expect(html).toContain('id="opponent-arc"');
    expect(html).toContain('id="hand"');
    expect(html).toContain('id="response-stack"');
    expect(html).toContain('id="action-rail"');
    expect(html).toContain('id="exchange"');
    expect(html).toContain("viewport-fit=cover");
    expect(html).not.toContain("fonts.googleapis.com");

    const server = createCoupServer();
    await new Promise<void>((resolve) => {
      server.httpServer.listen(0, "127.0.0.1", () => resolve());
    });
    const address = server.httpServer.address();
    if (!address || typeof address === "string") {
      throw new Error("No port");
    }
    try {
      const page = await fetch(`http://127.0.0.1:${address.port}/`);
      expect(page.ok).toBe(true);
      const body = await page.text();
      expect(body).toContain("opponent-arc");

      const font = await fetch(`http://127.0.0.1:${address.port}/fonts/cinzel-600.ttf`);
      expect(font.ok).toBe(true);
      expect(font.headers.get("content-type")).toBe("font/ttf");
    } finally {
      server.wss.close();
      server.httpServer.closeAllConnections();
      await new Promise<void>((resolve, reject) => {
        server.httpServer.close((err) => (err ? reject(err) : resolve()));
      });
    }
  });
});
