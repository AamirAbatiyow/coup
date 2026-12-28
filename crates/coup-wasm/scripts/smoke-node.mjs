import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const require = createRequire(import.meta.url);
const wasm = require(join(root, "pkg-node", "coup_wasm.js"));

const state = wasm.create_game(JSON.stringify({ playerIds: ["a", "b"], seed: 7 }));
const actions = JSON.parse(wasm.legal_actions(state, "a"));
if (!actions.some((command) => command.kind === "income")) {
  throw new Error("opening legal_actions omitted income");
}

const accepted = JSON.parse(
  wasm.validate_move(state, "a", JSON.stringify({ kind: "income" })),
);
if (accepted.ok !== true) {
  throw new Error("validate_move rejected a legal income");
}

const rejected = JSON.parse(
  wasm.validate_move(state, "b", JSON.stringify({ kind: "income" })),
);
if (rejected.ok !== false) {
  throw new Error("validate_move accepted an out-of-turn income");
}

if (wasm.format_action_summary(JSON.stringify({ kind: "tax" })) !== "Tax (Duke)") {
  throw new Error("format_action_summary mismatch");
}

const next = wasm.replay_step(state, "a", JSON.stringify({ kind: "income" }));
const replayed = wasm.replay_game(
  JSON.stringify({
    playerIds: ["a", "b"],
    seed: 7,
    steps: [{ playerId: "a", command: { kind: "income" } }],
  }),
);
if (next !== replayed) {
  throw new Error("replay_step diverged from replay_game");
}

const view = wasm.project_state(state, "a");
const viewActions = JSON.parse(wasm.legal_actions(view, "a"));
if (JSON.stringify(viewActions) !== JSON.stringify(actions)) {
  throw new Error("projected legal_actions drifted from full-state legal_actions");
}

console.log("wasm smoke pass");
