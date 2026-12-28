.PHONY: test build musl docker up down prove

CARGO ?= cargo
COMPOSE ?= docker compose -f infra/docker-compose.yml

test:
	$(CARGO) test --workspace --locked

build:
	$(CARGO) build --workspace --locked --release

musl:
	CC_x86_64_unknown_linux_musl=musl-gcc $(CARGO) build -p coup-observability --bin coup-server --release --locked --target x86_64-unknown-linux-musl

docker:
	docker build -f infra/Dockerfile -t coup:local .

up:
	$(COMPOSE) up --build -d
	$(COMPOSE) ps

down:
	$(COMPOSE) down

prove: test
	$(CARGO) build --workspace --locked
