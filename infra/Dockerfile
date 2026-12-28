# syntax=docker/dockerfile:1.7

FROM rust:1.100-alpine AS builder
RUN apk add --no-cache musl-dev binutils
WORKDIR /src

COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY .cargo ./.cargo
COPY crates ./crates

RUN cargo build -p coup-observability --bin coup-server --release --locked --target x86_64-unknown-linux-musl \
    && strip target/x86_64-unknown-linux-musl/release/coup-server \
    && mkdir -p /out/data \
    && cp target/x86_64-unknown-linux-musl/release/coup-server /out/coup-server

FROM scratch
COPY --from=builder /out/coup-server /coup-server
COPY --from=builder --chown=65532:65532 /out/data /data

ENV COUP_BIND=0.0.0.0:8080 \
    COUP_SNAPSHOT_STORE=sqlite \
    COUP_SNAPSHOT_PATH=/data/rooms.db \
    COUP_DRAIN_TIMEOUT_SECS=20 \
    RUST_LOG=info \
    COUP_LOG_FORMAT=json

USER 65532:65532
EXPOSE 8080
STOPSIGNAL SIGTERM
ENTRYPOINT ["/coup-server"]
