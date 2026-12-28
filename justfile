# Developer entry points. Recipes call the same scripts as the Makefile and CI.

set shell := ["bash", "-eu", "-o", "pipefail", "-c"]

scripts := "infra/ci-cd/scripts"

default:
    @just --list

ci:
    bash {{scripts}}/ci-all.sh

validate:
    bash {{scripts}}/validate-pipeline.sh

rust:
    bash {{scripts}}/rust-gate.sh

web:
    bash {{scripts}}/web-gate.sh

release-bin:
    bash {{scripts}}/release-static.sh

bench:
    bash {{scripts}}/bench-regression.sh

self-test:
    bash {{scripts}}/self-test.sh

fmt:
    bash -c 'source {{scripts}}/lib.sh; discover_rust; cd "$RUST_MANIFEST_DIR"; cargo fmt'
