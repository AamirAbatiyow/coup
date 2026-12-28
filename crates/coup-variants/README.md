# coup-variants

Pure Rust Coup room configuration and variant rules.

## Presets

- `RoomConfig::standard()` — 2–6 players, Ambassador court, official two-player starting coin (first player 1, other 2), Coup at 7 / mandatory at 10.
- `RoomConfig::official_two_player()` — official two-player draft: three sets of five, each player keeps one card, then one card is dealt from the third set.
- `RoomConfig::inquisitor()` — Inquisitor replaces Ambassador. Exchange draws 1. Examine looks at an opponent's card and may force a swap. Steal is blocked by Captain or Inquisitor.

Parse untrusted lobby input with `RoomConfig::parse`.

## Checks

```
cargo test -p coup-variants
```

The simulation suite plays 10,000 games across every variant and asserts card, coin, and deadlock invariants after every command.
