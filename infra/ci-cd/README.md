# CI/CD, release, and performance gates

This directory is the single source of truth for Coup quality gates. GitHub
Actions, `make`, and `just` all call the scripts in `scripts/`.

## Gates

| Gate | Script | What it proves |
| --- | --- | --- |
| Validate | `scripts/validate-pipeline.sh` | Workflow YAML parses, scripts pass `bash -n` / shellcheck / actionlint, and the CI contract is still encoded in the gate scripts |
| Rust | `scripts/rust-gate.sh` | `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --release` |
| Web | `scripts/web-gate.sh` | `npm run typecheck`, `npm test` |
| Release | `scripts/release-static.sh` | `x86_64-unknown-linux-musl` release binary is statically linked |
| Bench | `scripts/bench-regression.sh` | Median `gate_mix` ns/op stays within the committed baseline ratio |

## Discovery

The Rust and Web gates look for a real project first:

- Rust: `Cargo.toml`, then `rust/`, `server/`, `backend/`
- Web: `package.json`, then `web/`, `client/`, `frontend/`

If none exist, the gates run against `substrate/`. That keeps this pipeline
honest on an empty tree and automatically switches to the game workspace when
it lands. A discovered `package.json` must define `typecheck` and `test`.

## Performance baseline

`baselines/bench-baseline.json` stores the median ns/op for `gate_mix`. The
default allowed regression is 2.50x to absorb shared-runner noise. Override
with `BENCH_MAX_REGRESSION_RATIO`. Refresh the baseline with:

```bash
python3 infra/ci-cd/scripts/bench_regression.py --update-baseline
```

`--self-test` reruns the gate against a fake 1000x faster baseline and fails
if the tripwire does not fire.

## Local

```bash
make ci
# or
just ci
```
