# TLA+ / TLC hidden-information non-interference

Machine-checked proof that the online Coup table never leaks hidden cards.

The projection boundary is modeled 1-to-1 from:

- `packages/coup-engine/src/project.ts` (`projectStateForPlayer`)
- `src/shared/snapshot.ts` (`buildSnapshot`)
- `src/server/index.ts` (`broadcast` per player and spectator)

## Run

```bash
./scripts/verify-formal.sh
```

Requires Java 21+ and Node 22+. The unified gate downloads `tla2tools.jar` v1.8.0 if needed, runs TLC, captures the mutation counterexample, and replays TLC traces through the real TypeScript projection.

See `REPORT.md` for bounds, state counts, and the coverage map.
