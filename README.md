# coup

Online multiplayer Coup card game.

## CI/CD

Quality gates live in [`infra/ci-cd`](infra/ci-cd/README.md) and run from
[`.github/workflows`](.github/workflows/ci.yml).

```bash
make ci
```

Rust: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
`cargo test --release`, static musl release binary.

Web: `npm run typecheck`, `npm test`.

Performance: `infra/ci-cd/scripts/bench-regression.sh` fails the build when
the bench median regresses past the committed baseline.
