# coup-cluster

Horizontal room routing for a multi-node Coup cluster.

Each game room has a single writer. Nodes keep room logs locally. The only shared
writes are membership heartbeats (each node owns its own record) and per-room
leases updated with compare-and-swap.

## What it provides

- Consistent-hash placement for new rooms, sticky ownership for live rooms
- `ClusterBus` pub/sub trait with an in-memory fabric and a Redis-ready adapter
- Graceful handoff: freeze, snapshot, install, fence bump, unfreeze
- Split-brain fencing: minority partitions refuse writes; stale fences are rejected
- Idempotent claim, apply, migrate, heartbeat, and reconcile after crashes

## Test

```bash
cargo test --release
```
