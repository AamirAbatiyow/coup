# FP10 baseline scorecard

Recorded from `npm run visual-critic` on `cursor/visual-critic-harness-1034`, based on the text-first Coup UI.

## Gate

**FAIL** — 6 findings, all `missing-first-person-table-hierarchy`.

| Rule | Count |
| --- | ---: |
| `horizontal-overflow` | 0 |
| `clipped-button` | 0 |
| `unreadable-contrast` | 0 |
| `emoji-ui-icon` | 0 |
| `neon-gradient` | 0 |
| `excessive-floating-pills` | 0 |
| `missing-first-person-table-hierarchy` | 6 |

## Captures

Desktop `1280x800` and mobile `390x844` both reached lobby, active turn, challenge/block, and influence loss.

- Lobby: clean on both viewports. Table hierarchy is not required in lobby.
- Active turn, challenge/block, influence loss: each fails first-person table hierarchy on both viewports.

## What was fixed

The first critic run also flagged `#leave` as clipped on desktop active turn (`bottom: 804` in an `800`px viewport). Short-viewport CSS now keeps that control inside `1280x800`.

## What remains

The current game view is a stacked text document: Players list, Your cards, Actions, Event feed. It has no shared table surface, no opponent seats across the felt, and no local hand in the near field. That is the documented baseline for this branch. A first-person table UI should clear the remaining six findings.

Re-run:

```bash
npm run visual-critic
```

Use `npm run visual-critic:report` to write the scorecard without failing the process.
