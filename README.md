# coup

Online multiplayer Coup card game.

## Belief-tracking bots

`crates/coup-bot-pro` is a Rust Coup AI with three difficulties: Casual, Tactical, and Shark.

The bot reads a player observation only. It tracks public reveals, coin totals, and claim history, then keeps a legal hidden-card belief. It never reads an opponent's face-down cards.

Shark uses information-set Monte Carlo search: sample worlds from that belief, score candidate commands, and apply 1v1 endgame Coup timing.

```
cargo test --release -- --nocapture
```

Release win-rate table from that command, 2-player games, seats alternated:

| Matchup | Games | A wins | B wins | A win% | B win% |
| --- | ---: | ---: | ---: | ---: | ---: |
| Random vs Random | 1000 | 502 | 498 | 50.20% | 49.80% |
| Casual vs Random | 1000 | 735 | 265 | 73.50% | 26.50% |
| Tactical vs Random | 1000 | 899 | 101 | 89.90% | 10.10% |
| Shark vs Random | 5000 | 4489 | 511 | 89.78% | 10.22% |
| Shark vs Casual | 1000 | 659 | 341 | 65.90% | 34.10% |
| Shark vs Tactical | 1000 | 523 | 477 | 52.30% | 47.70% |

Shark vs Random is the 5,000-game proof. The Random vs Random row is the baseline.
