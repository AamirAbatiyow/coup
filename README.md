# coup

Online multiplayer Coup card game.

This branch adds the production security boundary: strict browser headers, WebSocket Origin checks, per-IP caps, reverse-proxy configs, and a threat model.

## Security boundary

```bash
cargo test -p coup-hardening
COUP_ENV=development cargo run -p coup-hardening
```

- Threat model: `docs/SECURITY_THREAT_MODEL.md`
- Caddy and nginx: `infra/hardening/`
- Library and tests: `crates/coup-hardening`

The hardened stub listens on `127.0.0.1:3456` and serves `/health` and `/ws`. Production should terminate TLS at Caddy or nginx and keep the app on loopback.
