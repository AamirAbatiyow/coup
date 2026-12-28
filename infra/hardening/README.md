# Deploy Coup behind a reverse proxy

The app listens on `127.0.0.1:3456`. Caddy or nginx terminates TLS, sets browser security headers, upgrades `/ws`, and writes the real client address into `X-Forwarded-For`.

## Configure the app

1. Copy `infra/hardening/env.example` to the service environment.
2. Set `COUP_ALLOWED_ORIGINS` to the public `https://` origin.
3. Keep `HOST=127.0.0.1` so only the local proxy can reach the app.
4. Keep `COUP_TRUSTED_PROXIES` limited to the proxy addresses.

## Run Caddy

1. Edit the site name in `infra/hardening/Caddyfile`.
2. Start Caddy with that file.
3. Confirm `https://coup.example.com/health` returns `ok` and a `Content-Security-Policy` header.

## Run nginx

1. Edit `server_name` and the certificate paths in `infra/hardening/nginx.conf`.
2. Run `nginx -t -c` against that file, then reload nginx.
3. Confirm `/ws` upgrades and idle tables stay connected past 30 seconds.

## Check the boundary

```bash
cargo test -p coup-hardening
```

The suite checks security headers, WebSocket Origin rejection, per-IP caps, and the proxy files.
