import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const html = readFileSync(new URL("../public/index.html", import.meta.url), "utf8");
const css = readFileSync(new URL("../public/styles.css", import.meta.url), "utf8");
const js = readFileSync(new URL("../public/app.js", import.meta.url), "utf8");

describe("first-person battlefield UI", () => {
  it("exposes the Arena-style table landmarks", () => {
    expect(html).toContain('id="battlefield"');
    expect(html).toContain('id="stack"');
    expect(html).toContain('id="hand"');
    expect(html).toContain('id="card-preview"');
    expect(html).toContain('id="treasury-coins"');
    expect(html).toContain("Resolution");
  });

  it("keeps hidden screens from overriding the hidden attribute", () => {
    expect(css).toContain("[hidden]");
    expect(css).toContain("display: none !important");
  });

  it("documents exact role ability and block rules for hover zoom", () => {
    expect(js).toContain("Blocks Foreign Aid.");
    expect(js).toContain("Blocks Assassination.");
    expect(js).toContain("Blocks Steal.");
    expect(js).toContain("Block rules.");
  });
});
