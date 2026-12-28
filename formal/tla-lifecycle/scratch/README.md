# Scratch mutation variants

These configs reuse `RoomLifecycle.tla` and flip one mutation constant.

- `BrokenHostTransfer.cfg` sets `MutateSkipHostTransfer = TRUE`. Connect and disconnect leave `hostId` unchanged. TLC must report `HostAlwaysValid` violated.
- `BrokenRematch.cfg` sets `MutateDirtyRematch = TRUE`. Rematch returns to `Playing` without resetting coins, windows, or deal epochs. TLC must report `RematchCleanReset` violated.

`run.sh` runs both configs, stores the counterexample traces under `traces/`, then re-checks the clean model.
