# coup-stats

Pure event-stream analyzer for Coup. It reads a game log and produces per-player stats, room-session totals, and post-game awards.

## Visibility boundary

Coup keeps face-down cards hidden until they are revealed. This crate follows the same rule:

- [`analyze_game_live`](src/lib.rs) may run during a game. The live report contains public counters only: claims, challenge outcomes, taxes, influence, and coins.
- Bluff frequency, bluff survival, and any other metric that needs to know whether a claim was true are available only from [`analyze_game_post_game`](src/lib.rs), and only after `game_over`.
- Hidden events (`cards_dealt`, `card_replaced`, `exchange_completed`) stay on the authoritative log. [`public_projection`](src/event.rs) strips them before a live consumer sees the stream.

A challenged claim is public once it is proved or conceded. An unchallenged claim stays unreadable until the game ends and the authoritative hands are consulted.

## Metrics

| Metric | Meaning |
| --- | --- |
| Bluff frequency | False claims divided by character claims |
| Bluff survival rate | Unchallenged or proved bluffs divided by bluffs |
| Successful challenges | Challenges that forced a concession |
| Failed challenges | Challenges that the claimant proved |
| Biggest comeback | Winner's largest standing deficit (`influence * 1000 + coins`) |

A claim is a bluff when the claimant did not hold the claimed role at claim time. Conceding a true claim still counts as a successful challenge, and it does not count as a bluff.

## Awards

Awarded after game over, and again for a finished room session. A zero score awards nobody. Ties keep every player who shares the top score.

- **Master Bluffer** — most surviving bluffs, then most bluffs
- **Human Lie Detector** — most successful challenges
- **Tax Collector** — most resolved Tax actions
- **Cold-Blooded** — most opposing influence removed by Coup or Assassinate

## Log contract

The first event is `game_started`. Post-game analysis also needs `cards_dealt` and `game_over`. Claiming actions and blocks open a claim that must close with `claim_proved`, `claim_conceded`, or `claim_unchallenged`.

## Test

```bash
cargo test --release
```
