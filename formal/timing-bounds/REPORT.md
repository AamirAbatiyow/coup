# Formal timing, rate-limit, and DoS bound report

This report covers FV16: timer safety, rate limiting, and bounded resource guarantees for the Coup multiplayer server.

## Inspected implementation

The live server is `src/server/index.ts`. Shared bounds live in `src/server/limits.ts`. Timeout move selection lives in `src/bot.ts`.

| Mechanism | Value / behavior |
| --- | --- |
| Response / window timeout | `RESPONSE_TIMEOUT_MS`, default **90_000 ms**. One timer per room covers `awaitAction`, challenge, block, prove, lose-influence, and exchange. |
| Auto-play | On expiry the server applies `timeoutCommand` for every waiting human, including disconnected seats. |
| Bot delay | `BOT_DELAY_MS`, default **350 ms**. |
| Reconnect grace | Seats stay reserved. The open window deadline **is** the grace window. A hello/reconnect does not extend it. |
| Room queue | One serialized `Promise` chain per room. |
| Rate limit | Per-socket token bucket: capacity **30**, refill **15/s**. |
| Queue cap | **64** client tasks plus **16** internal slots (**80** total). |
| Memory caps | 6 seats, 32 spectators, 512 processed command ids, 400 log lines, 16 KiB HTTP bodies. |
| Match clock | `256 * RESPONSE_TIMEOUT_MS` = **23_040_000 ms** at the default timeout. |

Windows that the timeout covers:

- `awaitAction`
- `awaitActionChallenge`
- `awaitBlock`
- `awaitBlockChallenge`
- `awaitProve`
- `awaitLoseInfluence`
- `awaitExchange`

## Defects found on the pre-proof server

The unified server already serialized commands, but four timing/DoS properties did not hold:

1. **Timer/action race.** A timeout callback captured no phase version. A late client action could resolve the open window, then the stale timeout auto-played the *next* window. Live probes reproduced this.
2. **Reconnect reset the 90s clock.** `broadcast()` always rescheduled `responseTimeoutMs` from now, so disconnect/reconnect extended the window past `T_max`.
3. **No rate limit or queue/memory cap.** An adversarial packet flood grew the per-room promise chain, `processed` map, and log without bound.
4. **6-player AFK matches could livelock.** Timeout preferred Income. Once the treasury hit 0, a table could sit at 9/9/8/8/8/8 coins forever because Income became a no-op and nobody was forced to Coup.

## Clean design now under proof

- Every successful command bumps `phaseVersion` and, when the window stays live, refreshes `windowDeadlineMs`.
- Timeout and bot callbacks record the version at schedule time and no-op if the version moved.
- Reconnect/disconnect broadcasts reschedule the timer for the *remaining* deadline.
- Token-bucket admission and a client queue cap drop excess packets before they enter room memory.
- Processed ids, logs, seats, and spectators are capped.
- Timeout coups when the actor can Coup and the treasury is empty, so AFK 6-player tables make progress.
- A match clock force-finishes any match that outlives `256` window timeouts.

## Properties

### BoundedWindowDuration

**Claim.** Every challenge/block/exchange/lose-influence window, and the turn window, terminates within `T_max` even if every opponent is AFK or disconnected.

**Proof.** Z3 encodes a discrete timed automaton: the window opens at `t=0` with `deadline=T_max`. AFK and disconnected seats send no legal action. Reconnect cannot change the deadline. The inductive invariant is `open => now <= deadline = T_max`. The negation `now > T_max /\ open` is unsatisfiable for all seven windows, both connected and disconnected. TLC checks the same invariant on `CoupTiming.tla` with `TMax=3`: **18 distinct states, no error**.

A reconnect-reset mutant is satisfiable in Z3 and violates `BoundedWindowDuration` in TLC.

Runtime probe: AFK and disconnected windows auto-played inside the configured timeout; reconnect near the deadline did not extend it.

### BoundedCommandQueue

**Claim.** Under token-bucket admission, per-room pending work and memory stay strictly bounded for any adversarial flood rate.

**Proof.** Z3 inductive invariant:

- `0 <= pending <= 80`
- `0 <= tokens <= 30`
- `processed <= 512`
- `log <= 400`
- `seats <= 6`
- `spectators <= 32`

Accepts are limited by remaining tokens and remaining queue slots. Extra packets drop. The invariant is preserved by flood, process, refill, and spectator join. Without the cap, `pending` exceeds 80 in one step. A sliding-window admission of 30 messages also fits under the 64-slot client queue.

TLC `QueueBounds.tla` (`Capacity=3`, `QueueMax=4`): **115 distinct states, no error**.

Runtime probe: a 40-packet burst on an 8-token bucket produced `rate_limited`.

### NoTimerRace

**Claim.** A late client action that arrives with timer expiry resolves atomically: either the client action or the timeout wins, never both.

**Proof.** The room queue serializes the two events. The winner bumps `phaseVersion`. The loser either sees a stale version (timeout) or an illegal phase (late command). Z3 shows `actionApplied /\ timeoutApplied` is unsatisfiable on the clean model. TLC clean model keeps `NoTimerRace`.

Runtime probe:  late Income at the deadline did not cause the next seat to be auto-played by a stale timeout.

### BoundedMatchLength

**Claim.** Match duration is bounded under the timers.

**Proof.**

- Engine simulation of the progressing timeout policy, 2–6 players, 40 seeds each: every AFK match terminated. Observed maximum: **107 windows**.
- Configured AFK/window budget: **256**.
- Z3: `107 * T_max <= 256 * T_max`, and no match can outlive the match clock.
- Default numeric bound: **23_040_000 ms** (6.4 hours). The match clock force-plays remaining decisions if humans keep acting just inside each window.

## Mutation proof

Mandatory check: remove atomic phase-version checking, then confirm the verifier catches the race; restore the check and confirm 0 errors.

| Design | Z3 | TLC |
| --- | --- | --- |
| Clean (`phaseVersion` check present) | UNSAT for action+timeout / stale timeout | `NoTimerRace` holds, 0 errors |
| Mutant (check removed) | SAT: action first, then stale timeout applies, `resolvedBy="both"` | `Invariant NoTimerRace is violated` |

TLC mutant trace:

1. Window opens at version 1.
2. Clock reaches `T_max`, timeout is queued.
3. Client action applies, version becomes 2.
4. Mutant timeout ignores the version, applies anyway, `staleTimeout=TRUE`, `resolvedBy="both"`.

The same suite also mutates reconnect to reset the deadline; Z3 and TLC both catch a window that stays open past `T_max`.

## How to run

```bash
formal/timing-bounds/run.sh
```

CI workflow: `.github/workflows/formal-timing-bounds.yml`.

## Result

`formal/timing-bounds/run.sh` completed with:

- Z3: all required properties unsat for the negation; mutants sat
- TLC clean timing + queue: 0 errors
- TLC phase-version mutant: race detected
- TLC reconnect-reset mutant: window bound violated
- Runtime probe: AFK, disconnect, reconnect grace, timer race, rate limit
- Existing harness: pass

Clean design: **0 errors**.
