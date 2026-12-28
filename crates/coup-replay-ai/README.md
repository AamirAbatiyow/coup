# coup-replay-ai

Deterministic Coup replay, spectator scrubber, and card-counting bots.

A replay stores a seed, the player roster, and the action stream. `Scrubber` steps that stream forward and backward. `transcript_json` and `transcript_text` export a match log. Pass `god = true` after the match to mark bluffs.

`SmartBot` counts face-up cards, skips claims for roles with zero remaining copies, and blocks or challenges with mixed probabilities.

```
cargo test -p coup-replay-ai
```
