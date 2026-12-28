# TLA+ / TLC core Coup verification

Machine-checked model of the Coup engine state machine in
`packages/coup-engine`.

## Run

```bash
./formal/tla-core/run.sh
```

The script installs `tla2tools.jar` if needed, parses `Coup.tla`, model-checks
the 2-player bounded configuration, injects a scratch mutant, records the TLC
counterexample, then re-checks the original spec.

Java 11+ is required. See `REPORT.md` for bounds, invariants, and the coverage
map. See `STATECHART.md` for the phase chart.
