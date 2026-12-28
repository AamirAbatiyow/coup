import { runSimulations } from "./simulate.js";

const count = Number(process.argv[2] ?? 1000);
const started = Date.now();
const results = runSimulations(count);
const elapsed = Date.now() - started;
const byPlayers = new Map<number, number>();
for (const result of results) {
  byPlayers.set(result.playerCount, (byPlayers.get(result.playerCount) ?? 0) + 1);
}
console.log(
  JSON.stringify(
    {
      games: results.length,
      elapsedMs: elapsed,
      byPlayers: Object.fromEntries(byPlayers),
      maxSteps: Math.max(...results.map((r) => r.steps)),
      avgSteps:
        results.reduce((sum, r) => sum + r.steps, 0) / Math.max(1, results.length),
    },
    null,
    2,
  ),
);
