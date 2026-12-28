# syntax=docker/dockerfile:1.7

FROM node:22-alpine AS web
WORKDIR /src
COPY package.json package-lock.json tsconfig.json ./
COPY packages ./packages
COPY scripts ./scripts
COPY src ./src
RUN npm ci && npm run build

FROM rust:1-alpine AS builder
RUN apk add --no-cache musl-dev
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
RUN rustup target add x86_64-unknown-linux-musl \
    && cargo build -p coup-server --bin coup-server --release --locked --target x86_64-unknown-linux-musl \
    && strip target/x86_64-unknown-linux-musl/release/coup-server

FROM scratch
COPY --from=builder /src/target/x86_64-unknown-linux-musl/release/coup-server /coup-server
COPY --from=web /src/public /public
ENV HOST=0.0.0.0 \
    PORT=8080 \
    PUBLIC_DIR=/public \
    BOT_DELAY_MS=850 \
    RESPONSE_TIMEOUT_MS=90000 \
    RUST_LOG=info
EXPOSE 8080
STOPSIGNAL SIGTERM
ENTRYPOINT ["/coup-server"]
