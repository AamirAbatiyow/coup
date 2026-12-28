import assert from "node:assert/strict";
import test from "node:test";
import { checksum, pipelineBanner } from "./index.js";

test("banner is the CI contract name", () => {
  assert.equal(pipelineBanner(), "coup-ci-web-gate");
});

test("checksum is deterministic", () => {
  assert.equal(checksum("coup"), checksum("coup"));
  assert.notEqual(checksum("coup"), checksum("Coup"));
});
