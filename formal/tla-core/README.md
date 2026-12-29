# TLA+ / TLC core Coup verification

Machine-checked model of the Coup engine state machine in
`packages/coup-engine`.

## Run

```bash
./scripts/verify-formal.sh
./scripts/verify-formal.sh --full
```

The unified gate downloads `tla2tools.jar` if needed, model-checks `CoupFast.cfg`
in CI (`Coup2.cfg` with `--full`), and injects a scratch CardConservation mutant.

Java 11+ is required. See `REPORT.md` for bounds, invariants, and the coverage
map. See `STATECHART.md` for the phase chart.
