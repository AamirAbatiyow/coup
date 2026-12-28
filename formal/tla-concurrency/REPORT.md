# TLA+ / TLC report: multiplayer WebSocket concurrency

This suite machine-checks concurrent command handling for one Coup room. The model is an abstraction of the live server, not a second implementation of the rules engine.

## What was inspected

| Server mechanism | Location | Model counterpart |
| --- | --- | --- |
| Per-room Promise queue | `src/server/index.ts` `enqueue` (lines 104-111) | `Serialize = TRUE`: messages append to `inbox` and `HandleSerialized` pops the head |
| Idempotency cache | `Room.processed` (line 80); lookup/store at lines 770-789 | `CacheResults = TRUE`: key `<<player, commandId>>` in `processed` |
| Engine apply + phase guards | `applySeatCommand` lines 314-328; `packages/coup-engine/src/apply.ts` | `Apply` / `ApplyChallenge` / `ApplyBlock` / `ApplyPass` |
| Session-token reconnect | `hello` handler lines 605-638 | `Reconnect` with matching token restores `conn`; bad token leaves the seat disconnected |
| Disconnect | socket `close` lines 814-832 | `Disconnect` enqueues a drop; in-flight commands may still deliver |
| Response timeout | `scheduleTimeout` lines 368-413; `timeoutCommand` prefers `pass` | `TimeoutSerialized` / `TimeoutMutant` auto-pass a window once |
| Wire command id | `src/shared/protocol.ts` `commandId`; client `crypto.randomUUID()` | each fresh send mints a new id; retransmit reuses it |

The real Node handler is synchronous, so two command bodies do not interleave inside one process today. The queue still serializes commands with hello, disconnect, bot, and timeout tasks. The TLA+ mutant removes that serialization and lets two handlers read-modify-write the same snapshot, which is the race the queue is there to rule out.

## Model

`CoupRoom.tla` has three seats `A`, `B`, `C`. The network is a set of messages with unique `msgId`s, so delivery order is nondeterministic. Retransmit copies a previously issued command with the same `commandId`. Clients may disconnect and reconnect with a session token in the reconnect scenario.

Scenarios:

- `challenge`: tax window already open. `B` and `C` may `challenge`, `pass`, or illegally `block`.
- `block`: foreign-aid block window. Pending seats may `block`, `pass`, or illegally `challenge`.
- `idem`: income-only turns, including a retransmit of `A`'s first `commandId` after the turn returns to `A`.
- `reconnect`: challenge window plus one disconnect and token hello.
- `stale`: `B` may send `income` during `A`'s turn; used only for the residual window-binding check.

Bounds are finite (`MaxWindow`, `MaxIssued`, `MaxMsg`, `MaxNet`). TLC explored every reachable state inside those bounds.

## Properties checked on the real design

`Serialize = TRUE`, `CacheResults = TRUE`.

1. **SingleWindowResolution.** At most one `challenge` or `block` winner is recorded for a window.
2. **CommandIdempotency.** A `commandId` applies its effect at most once (`applyCount[key] <= 1`).
3. **Linearizability.** Server `game` equals `ghost`, the sequential replay of unique accepted commands (and timeouts).
4. **NoStalePhaseMutation.** A delayed command from an earlier window cannot mutate the current window when that `commandId` was already processed, or when the command is illegal in the current phase.

TLC 1.8.0, Java 21, `bash formal/tla-concurrency/run.sh`:

| Config | Distinct states | Depth | Result |
| --- | ---: | ---: | --- |
| `CoupRoomChallenge.cfg` | 20,101 | 15 | 0 errors |
| `CoupRoomBlock.cfg` | 24,641 | 15 | 0 errors |
| `CoupRoomIdem.cfg` | 749 | 16 | 0 errors |
| `CoupRoomReconnect.cfg` | 1,626,581 | 18 | 0 errors |
| Challenge re-check after mutation | 20,101 | 15 | 0 errors |
| Idem re-check after mutation | 749 | 16 | 0 errors |

The serialized queue makes the first legal challenge or block close the window. Later commands see `awaitProve` or `awaitBlockChallenge` and the engine rejects them. A retry of a cached `commandId` returns the stored result and does not call `apply` again. Reconnect only flips `connected`; it does not replay commands.

## Mutation proof

Scratch mutants live only as TLC configs. The TLA+ module is parameterized; the real `.tla` file is not edited and reverted.

### No room lock and no idempotency cache

`CoupRoomMutant.cfg`: `Serialize = FALSE`, `CacheResults = FALSE`. Two workers snapshot `game`, apply locally, and write back.

TLC violated **SingleWindowResolution**. Exact race (full dump in `traces/mutant-no-lock.txt`):

1. Window 1 is `awaitActionChallenge` after `A` taxes. Pending `{B, C}`.
2. `B` sends `challenge` (`commandId <<"B",1>>`). `C` sends `challenge` (`commandId <<"C",1>>`).
3. Both messages deliver into `ready`. Worker 1 and worker 2 each snapshot the same open window.
4. Worker 1 commits `C`'s challenge: phase `awaitProve`, `challenger = C`, `windowWinners[1] = {"challenge:C"}`.
5. Worker 2 commits `B`'s challenge from the stale snapshot: `challenger = B`, `windowWinners[1] = {"challenge:B", "challenge:C"}`.
6. Ghost replay still has `challenger = C`. Linearizability is also broken.

That is two challenge winners in one window.

### Queue kept, idempotency cache removed

`CoupRoomMutantIdem.cfg`: `Serialize = TRUE`, `CacheResults = FALSE`.

TLC violated **CommandIdempotency**. Exact race (full dump in `traces/mutant-no-idempotency.txt`):

1. `A` sends `income` with `commandId <<"A",1>>`. The command applies. `A` coins become 3. The turn moves on.
2. The network retransmits the same `commandId`. The copy stays in flight while `B` and `C` take income.
3. The turn returns to `A`. The delayed retry is legal again because the cache is gone.
4. `applyCount[<<"A", <<"A",1>>>>] = 2`. `A` coins become 4.

The real cache at `src/server/index.ts` lines 770-789 stops that second apply.

After both mutants, the real configs were checked again: **0 errors**.

## Residual finding: commands are not window-bound

The wire command carries `commandId` and `command`, not a window or turn id. Engine phase checks reject a delayed `block` that arrives in `awaitProve`. They do not reject a delayed first delivery that has become legal in a later window.

`CoupRoomStrict.cfg` checks **StrictDelayedWindow**: any command whose `obsWindow` is behind the current window must leave `game` unchanged. TLC found this counterexample (`traces/strict-delayed-window.txt`):

1. `A` is actor in window 1. `B` sends `income` out of turn (`obsWindow = 1`). `A` also sends `income`.
2. `A`'s income applies. Window becomes 2, actor `B`.
3. `B`'s delayed `income` is now legal and applies. Coins `B` become 3.

Honest clients send a fresh UUID only for a currently legal move, and retries reuse that id, so the idempotency cache covers retransmit. A first delivery that was illegal when sent, then becomes legal after a delay, is outside the four checked invariants. Binding commands to `turn`/`window` would close that gap; this suite records it and does not change the protocol.

## How to reproduce

```bash
bash formal/tla-concurrency/run.sh
```

The script installs nothing globally. It downloads `tla2tools.jar` v1.8.0, checks SHA1 `125b1b2e65ce3d6568a7a0d4b6305f3b64ecd23b`, runs the real configs, records mutant traces, then re-checks the real design.

## Statechart

The room handler and phase windows are in [`statechart.mmd`](statechart.mmd).

```mermaid
stateDiagram-v2
    [*] --> Connected: hello(sessionToken)

    Connected --> Queued: command / drop / hello / timeout
    Queued --> HandleHead: room.queue Promise chain
    HandleHead --> IdempotentReplay: processed.has(seat:commandId)
    IdempotentReplay --> Broadcast: cached ok or error
    HandleHead --> ApplyEngine: unseen commandId
    ApplyEngine --> Rejected: wrongPhase / notActor / alreadyResponded
    ApplyEngine --> AwaitAction: income resolved
    ApplyEngine --> AwaitActionChallenge: tax / steal / assassinate / exchange
    ApplyEngine --> AwaitBlock: foreignAid or unchallenged blockable action
    ApplyEngine --> AwaitProve: first challenge wins the window
    ApplyEngine --> AwaitBlockChallenge: first block wins the window
    Rejected --> Broadcast
    AwaitActionChallenge --> AwaitProve: challenge
    AwaitActionChallenge --> AwaitBlock: all pass and action is blockable
    AwaitActionChallenge --> AwaitAction: all pass and tax resolves
    AwaitBlock --> AwaitBlockChallenge: block
    AwaitBlock --> AwaitAction: all pass, action resolves
    AwaitBlockChallenge --> AwaitProve: challenge the block
    AwaitBlockChallenge --> AwaitAction: all pass, block stands
    AwaitProve --> AwaitAction: prove or concede
    Broadcast --> Connected
    Connected --> Disconnected: socket close
    Disconnected --> Queued: hello(sessionToken) reconnect
    AwaitActionChallenge --> TimeoutPass: RESPONSE_TIMEOUT_MS
    AwaitBlock --> TimeoutPass: RESPONSE_TIMEOUT_MS
    TimeoutPass --> HandleHead
```
