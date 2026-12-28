# Formal verification

One command runs the consolidated gate:

```bash
./scripts/verify-formal.sh
./scripts/verify-formal.sh --full
```

The default mode is the pull-request gate: bounded TLC, Z3 inductive proofs with a short BMC horizon, Lean 4, and live TypeScript witnesses. `--full` re-runs the exhaustive TLA+ core graph, the WebSocket reconnect graph, and the original Z3 BMC horizons.

GitHub Actions runs the fast gate on every pull request via `.github/workflows/formal-verification.yml`.

## Proved invariants

| Invariant | Meaning | Where it is checked |
| --- | --- | --- |
| Card Conservation | The 15 character cards stay a partition of hands, revealed piles, the Court deck, and Ambassador Exchange draws. Each role stays at exactly 3 copies. | TLA+ core `CardConservation`; Lean `card_count_preserved` / `role_multiset_preserved`; Z3 card-count safety; live `checkInvariants` |
| Coin Non-Negativity | Player coins and the treasury never drop below 0. Coin totals stay equal to the bank. | TLA+ core `CoinsNonNegative` / `CoinAccounting`; Lean `coins_nonneg_preserved`; Z3 inductive coin safety |
| Mandatory Coup at 10 | A player with 10 or more coins may only Coup. Income and other actions are illegal. | TLA+ core `MandatoryCoupAtTen`; Z3 `must_coup_*`; live engine witness |
| Non-Interference / Zero Hidden-Card Leakage | A viewer sees only their own hidden cards. Permuting another seat's hidden cards, or the Court deck order, does not change any other snapshot. Spectators see no unrevealed ids. | TLA+ non-interference suite; live projection leak scan |
| Single Window Resolution | At most one challenge or block wins a response window. The first legal command closes the window; later duplicates are rejected. | TLA+ WS `SingleWindowResolution` |
| Command Idempotency | Retrying a `commandId` never applies its effect twice. | TLA+ WS `CommandIdempotency`; live duplicate-command witness |
| Ambassador Exchange Conservation | Draw 2, return 2, shuffle back: hand size, deck size, and the card multiset are preserved. Invalid returns are rejected. Fisher–Yates is a permutation. | Lean exchange theorems; Z3 bounded exchange checks; TypeScript conformance |
| Bounded Timer Liveness | An open human window closes within `RESPONSE_TIMEOUT_MS`. The timeout auto-plays waiting seats, so a stalled table makes progress. | TLA+ `CoupTimer` safety + liveness; live short-timeout witness |

## Window binding

WebSocket commands carry `windowId` and `turnId` from the latest snapshot. The room rejects a first delivery whose ids do not match the open window, including a delayed command that would become legal later. Duplicate `commandId` retries still hit the idempotency cache first. TLC checks `StrictDelayedWindow` on that design. Dropping the binding restores the delayed-income counterexample.

## Layout

- `formal/tla-core/` — Coup engine state machine (`CoupFast.cfg` for CI, `Coup2.cfg` for `--full`)
- `formal/tla-concurrency/` — serialized room queue, idempotency cache, reconnect, window/turn binding
- `formal/tla-noninterference/` — hidden-information projection
- `formal/tla-timing/` — bounded response-timer liveness
- `formal/z3-smt/` — inductive SMT proofs, mutation queries, engine witnesses
- `formal/lean-conservation/` — unbounded card and coin conservation
- `formal/ambassador-exchange/` — exchange and shuffle proofs
- `formal/ts/live.ts` — witnesses against `@coup/engine` and the live server

## Bounds

TLA+ core `--full` is the 2-player, bank-10 instance (about 40.5 million generated states). Fast CI model-checks the same invariants for the first 10 engine transitions. Card ids are abstracted to role bags; shuffle is a nondeterministic bag draw. Z3 abstracts cards to counts and proves the inductive invariant for 2–6 players. Lean proofs are unbounded and use only `propext`, `Classical.choice`, and `Quot.sound`.
