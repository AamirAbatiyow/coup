# Developer entry points. Every target delegates to infra/ci-cd/scripts so
# local runs and GitHub Actions execute the same gates.

SHELL := /usr/bin/env bash
.SHELLFLAGS := -eu -o pipefail -c
.DEFAULT_GOAL := help

SCRIPTS := infra/ci-cd/scripts

.PHONY: help ci validate rust web release-bin bench self-test fmt

help:
	@printf '%s\n' \
	  'make ci           Run validate + rust + web + static release + bench' \
	  'make validate     Check workflow YAML, scripts, and the CI contract' \
	  'make rust         cargo fmt --check, clippy -D warnings, test --release' \
	  'make web          npm run typecheck && npm test' \
	  'make release-bin  Build and verify a static release binary' \
	  'make bench        Run the benchmark regression gate' \
	  'make self-test    Prove gates pass and the bench tripwire fails closed' \
	  'make fmt          Format the discovered Rust crate'

ci:
	bash $(SCRIPTS)/ci-all.sh

validate:
	bash $(SCRIPTS)/validate-pipeline.sh

rust:
	bash $(SCRIPTS)/rust-gate.sh

web:
	bash $(SCRIPTS)/web-gate.sh

release-bin:
	bash $(SCRIPTS)/release-static.sh

bench:
	bash $(SCRIPTS)/bench-regression.sh

self-test:
	bash $(SCRIPTS)/self-test.sh

fmt:
	bash -c 'source $(SCRIPTS)/lib.sh; discover_rust; cd "$$RUST_MANIFEST_DIR"; cargo fmt'
