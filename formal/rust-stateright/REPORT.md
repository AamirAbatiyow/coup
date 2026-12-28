# Stateright report: Coup multiplayer room actor

This crate model-checks the multiplayer room protocol in `src/server/index.ts` with [Stateright](https://docs.rs/stateright/0.31.0/stateright/) 0.31. `ActorModel` implements `stateright::Model`. Every exhaustive run uses `Checker::spawn_bfs()` and/or `Checker::spawn_dfs()`.

The TypeScript server serializes each room on `enqueue`. The model uses one room actor, so one message is applied at a time. Client actors create or join, bind a session token with `Hello`, play turn/challenge/block/prove commands, disconnect, and reconnect.

## What is modeled

| Real server behavior | Model |
| --- | --- |
| HTTP create / join, then WebSocket `hello` | `Create` / `Join` assign a seat and token; `Hello` binds the socket |
| Seat tokens and occupant ids | Unique `(seat, token)` pairs; two clients cannot own one seat |
| Reconnect token rebind | `Hello` with the stored token replaces the previous socket |
| Host transfer on disconnect | `transferHost`: if the host is disconnected, the first connected seat becomes host |
| Serialized command queue | Room actor mailbox |
| `occupantId:commandId` dedup | `processed` map; a duplicate returns the cached result |
| First challenge / block wins | Reduced engine matching `applyChallenge` / `applyBlock` |
| Snapshots after mutation | Room broadcasts a compact snapshot to bound sockets |

The reduced engine keeps influence counts instead of hidden cards. Starting influence is 1 so a bounded command budget can finish a 3-player game. Challenge windows, first-response-wins, concede, elimination, and winner detection follow the TypeScript rules.

## Network

The exhaustive session and match models use `Network::new_ordered`. That matches a WebSocket: messages on one client-room link stay ordered, while messages from different clients still race at the room actor.

Additional probes cover the harder network cases:

| Probe | Network | Loss |
| --- | --- | --- |
| `reordering_probe` | unordered, non-duplicating | no |
| `lossy_probe` | ordered | yes |
| `duplicating_probe` | unordered, duplicating | yes |

Stateright's own docs note that loss is indistinguishable from unbounded delay when invariants do not inspect the network. The exhaustive models therefore keep delay and reordering, and the lossy/duplicating probes re-check the safety properties.

Match clients retransmit each command once with the same `commandId`. That is the production client's retry under a unreliable link, and it is what the dedup guard must absorb.

## Bounds

These bounds are part of the claim. States outside a bound are not explored.

| Model | Clients | Network cap | Room messages | Commands / client | Other |
| --- | --- | --- | --- | --- | --- |
| Session | 3 | 8 | 14 | 0 | create, join, hello, start, host disconnect/reconnect |
| Match | 3 | 8 | 20 | 4 | live game, tax/challenge/concede, retransmit, host disconnect/reconnect |
| Block match | 2 | 6 | 10 | 2 | foreign aid and block window |
| Mutation | 3 | 6 | 10 | 2 | same protocol, smaller budget |
| Lossy probe | 2 | 5 | 8 | 1 | `LossyNetwork::Yes` |
| Reordering probe | 2 | 5 | 10 | 0 | unordered session |
| Duplicating probe | 2 | 4 | 8 | 1 | unordered duplicating + loss |

Client nondeterminism is limited to the races the protocol must survive: host start after two seats, tax, challenge, concede, one host disconnect, and reconnect.

Out of scope for this checker: spectators, bots, rematch, schema fuzzing, hidden-card projection, and 4-6 player tables. Those remain covered by `test/harness.ts` and the engine fuzz suite.

## Properties

Always:

- `no_double_seat_ownership`
- `no_double_challenge_resolution`
- `idempotent_command_processing`
- `single_host_when_nonempty`

Sometimes:

- `game_completes_with_winner` (match / block models)
- `reconnect_succeeds_mid_game`
- `host_failover_succeeds`

Session does not play commands, so `game_completes_with_winner` is not expected there. The match model is the completion witness.

## Exact unique states

Measured with `cargo run --release --bin probe -- all` and `cargo test --release` on this revision. BFS and DFS visited the same unique-state counts.

| Model | Strategy | Unique states | Generated states | Max depth | Result |
| --- | --- | ---: | ---: | ---: | --- |
| Session | BFS | 459824 | 1266294 | 50 | 0 safety violations; reconnect and host failover reachable |
| Session | DFS | 459824 | 1266294 | 50 | same |
| Match | BFS | 505983 | 1569961 | 63 | 0 safety violations; winner, reconnect, and host failover reachable |
| Match | DFS | 505983 | 1569961 | 63 | same |
| Block match | BFS | 1259 | 2954 | 29 | 0 safety violations |
| Lossy probe | BFS | 6846 | 22363 | 19 | 0 safety violations |
| Reordering probe | BFS | 18643 | 57050 | 31 | 0 safety violations |
| Duplicating probe | BFS | 978348 | 3992580 | 39 | 0 safety violations |
| Mutation baseline | BFS | 4335 | 11943 | 37 | 0 safety violations |
| Dedup disabled | BFS | 4477 | 12574 | 37 | counterexample for `idempotent_command_processing` |
| Single-resolution disabled | BFS | 6006 | 17127 | 37 | counterexample for `no_double_challenge_resolution` |

## Coverage map

| Protocol event | Session | Match | Probes |
| --- | --- | --- | --- |
| Create and host seat | yes | pre-seated | reordering |
| Concurrent joins and distinct seats | yes | n/a | reordering |
| Hello bind and token rebind | yes | yes | all |
| Start with two or more seats | yes | already started | reordering |
| Serialized tax / challenge / concede | no | yes | lossy, duplicating |
| Simultaneous challenges | no | yes | mutation |
| Foreign aid / block | no | block match | |
| Command retransmit / dedup | no | yes | duplicating, mutation |
| Disconnect and reconnect mid-game | yes | yes | all |
| Host failover | yes | yes | all |
| Game ends with one winner | no | yes | block match |

## Mutation proof

`cargo test --release` includes two mutation tests.

1. Disable `command_dedup`. Stateright finds a path of length 36 in which seat 0 sends `Tax` with `commandId=1`, the room opens the challenge window, and the retransmit of the same `commandId` is applied again. The production actor, with dedup enabled, explores 4335 unique states and reports 0 violations of `idempotent_command_processing`.
2. Disable `single_resolution`. Stateright finds a path of length 35 in which seat 1's challenge moves the game to `AwaitProve { challenger: SeatId(1) }`, then seat 2's challenge resolves the same window again as `AwaitProve { challenger: SeatId(2) }`. The production actor reports 0 violations of `no_double_challenge_resolution`.

The real actor therefore passes, and each disabled guard produces an exact counterexample path.

## How to reproduce

```bash
formal/rust-stateright/run.sh
```

That runs `cargo test --release` and prints the checker counts. CI runs the same release tests in `.github/workflows/stateright.yml` and in the `stateright` job of `.github/workflows/ci.yml`.
