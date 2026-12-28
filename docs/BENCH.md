# Load and latency measurements

These numbers come from `./scripts/run-bench.sh bench-out` on a 4-core Linux host with rustc 1.101.0. The server and the load generator shared that host. Builds were `--release`.

## Claim

At 1000 rooms and 4000 WebSocket clients, the tuned server (`--lock per-room --codec bin`) is faster than the baseline (`--lock global --codec json`).

Median of 5 runs per side:

| Metric | Baseline | Tuned |
| --- | ---: | ---: |
| actions/sec | 16080.7 | 20076.3 |
| p50 action RTT | 14799 us | 11807 us |
| p95 action RTT | 20271 us | 15655 us |
| p99 action RTT | 25247 us | 18015 us |

Each run completed 63000 actions and 1000 games. Errors were 0. Seq gaps, coin breaks, card-count breaks, hand breaks, and hidden-field leaks were 0 across 256000 views per run.

Baseline actions/sec ranged from 14421.6 to 16608.0. Tuned ranged from 17865.7 to 20219.5. The ranges do not overlap.

Baseline p50 ranged from 13935 us to 15463 us. Tuned ranged from 11503 us to 12351 us.

One baseline run had p95 60895 us and p99 88255 us. The other four baseline p95 values sat between 17599 us and 20687 us. The median still uses all five runs.

## Codec microbench

`coup-bench codec --iters 20000` timed one `State` message for a 4-player view:

- JSON encode 810 ns, decode 1684 ns, 565 bytes
- bincode encode 67 ns, decode 129 ns, 165 bytes

## Isolation

Three alternating 1000-room runs separated the two levers:

- global + JSON: median 17251.7 actions/sec, p50 13647 us
- per-room + JSON: median 17823.3 actions/sec, p50 13223 us
- per-room + bincode: median 21811.7 actions/sec, p50 10503 us

The lock change is small. The codec change is the lever that moves the 1000-room number.

A 4000-client ping flood did not give a stable JSON vs bincode winner across three alternating pairs. Ping frames are small, so codec cost is not the limiter there.

## Memory

After 1000 started rooms and 4000 connected clients:

- baseline RSS delta 50772 KB, 51990 bytes/room
- tuned RSS delta 49156 KB, 50335 bytes/room

Idle server RSS was about 4.2 MB.

## Soak

250 rooms, 4 players, 20 seconds, rematch on game over:

- baseline: 310916 actions, 4778 games, p50 584 us, 0 errors, 0 invariant breaks
- tuned: 309617 actions, 4811 games, p50 441 us, 0 errors, 0 invariant breaks

RSS at the end of soak was 18372 KB baseline and 18216 KB tuned.

## Limiter

During a 1000-room JSON run, `coup-server` sat near 86% CPU and `coup-bench` near 110% CPU on 4 cores. The host was not out of cores. Throughput is bounded by 4000 live sockets, one in-flight action per room, and fan-out of four player views after each command.

JSON encode of one view is under 1 us. Four encodes cannot explain a 12 ms to 15 ms p50. The end-to-end win from bincode is smaller frames and cheaper decode on 4000 clients, not a faster rules engine.

Debug builds are not comparable. A debug 1000-room run measured p50 65471 us.

## Reproduce

```
./scripts/run-bench.sh bench-out
```
