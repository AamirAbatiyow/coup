# coup

Online multiplayer Coup card game.

## Run locally

```bash
cargo test --workspace --locked
cargo run -p coup-observability --bin coup-server
```

The server listens on `COUP_BIND` (default `0.0.0.0:8080`) or `PORT`.

| Path | Purpose |
| --- | --- |
| `/healthz` | Liveness |
| `/readyz` | Readiness; 503 while draining or if the snapshot store is down |
| `/metrics` | Prometheus metrics |
| `/rooms` | Create or list rooms |
| `/ws/:room_id` | Player WebSocket |

Snapshot backends: `COUP_SNAPSHOT_STORE=sqlite` (default) or `memory`. SQLite uses WAL and `synchronous=FULL` at `COUP_SNAPSHOT_PATH`.

On `SIGTERM` the process marks `/readyz` unready, rejects new joins, persists rooms, waits for sockets to close, then exits.

## Deploy

```bash
docker compose -f infra/docker-compose.yml up --build
fly deploy
```

Render reads `render.yaml`. Fly needs a volume named `coup_data` mounted at `/data`.
