# Visual & anti-AI-slop critic

Reusable Playwright harness for the Coup table. It boots the real server, plays a bot game through lobby → active turn → challenge/block → influence loss, captures desktop `1280x800` and mobile `390x844` screenshots, and scores the live DOM/CSS against a fixed anti-slop gate.

## Run

```bash
npx playwright install chromium
npm run visual-critic
```

Artifacts land in `tools/visual-critic/artifacts/`:

- `desktop-1280x800-*.png` and `mobile-390x844-*.png`
- `scorecard.json` and `scorecard.md`

`--report-only` writes the scorecard and exits 0 even when the gate fails. Use that when documenting a known baseline.

The current text-first UI baseline is recorded in `SCORECARD.md`: overflow, contrast, emoji, neon, and pills are clean after the Leave-button clip fix; game phases still fail first-person table hierarchy.

## Gate rules

| Rule | What it catches |
| --- | --- |
| `horizontal-overflow` | Document or element wider than the viewport |
| `clipped-button` | Button text clipped, or control cut off by the viewport |
| `unreadable-contrast` | Text below WCAG AA (4.5:1 normal, 3:1 large) |
| `emoji-ui-icon` | Emoji used as a control, heading, or icon |
| `neon-gradient` | Generic purple/cyan neon gradients or glow shadows |
| `excessive-floating-pills` | Eight or more pill chips, or floating pill overlays |
| `missing-first-person-table-hierarchy` | Game view is a stacked document instead of opponents-across / hand-near / shared table |

Lobby captures skip the table-hierarchy rule. Game phases require it.

## Prove the auditor

```bash
npx vitest run tools/visual-critic/tests/auditor.test.ts
```

The slop fixture must trip every rule. The clean first-person table fixture must pass with zero findings.

## First-person markers

Future table UIs should expose:

- `[data-region="table"]` or `.play-surface` for the shared felt
- `[data-seat="opponent"]` for rival seats in the far field
- `[data-seat="self"]` or `[data-region="hand"]` for the local hand in the near field
