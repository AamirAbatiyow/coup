# Coup security threat model

This document explains what Coup must protect in production, who can attack it, and which controls close each path. The enforcing code lives in `crates/coup-hardening`. The edge configs live in `infra/hardening`.

## System and trust boundaries

Coup is a browser card game. The browser loads the table UI and opens a WebSocket to `/ws`. A reverse proxy terminates TLS and forwards HTTP and WebSocket traffic to the app on loopback. The app holds room state, hidden cards, and reconnect tokens in memory.

```
browser  --TLS-->  Caddy or nginx  --loopback-->  Coup app
                      |                              |
                 public edge                    trusted process
```

Trust stops at three lines:

- The browser is untrusted. Any page on the internet can try to open a socket or frame the table.
- The reverse proxy is trusted only for TLS, client IPs, and hop headers.
- Other players are untrusted. They see a projected view, never another seat's hidden cards.

## Assets

| Asset | Why it matters |
|---|---|
| Hidden influence cards and court order | A leak decides the game. |
| Reconnect session tokens | A stolen token takes a seat. |
| Room membership and turn order | A forged command can act as another player. |
| Availability of `/ws` | A table that cannot keep a socket cannot finish a game. |
| TLS session and origin identity | A downgrade or lookalike host steals tokens and cards. |

## Attackers

- A remote user who can open the public site.
- A malicious site that a player visits in another tab.
- A player at the table who tampers with client messages.
- A network attacker on plain HTTP.
- A bot that opens sockets until the process runs out of file descriptors.

## Threats and controls

### Cross-site WebSocket hijack

A hostile page can ask the victim's browser to open `wss://coup.example.com/ws`. Cookies are not the only risk. If the socket accepts any Origin, the hostile page can play or spectate with the victim's stored reconnect token.

Control: `coup-hardening` parses `Origin` at the handshake. Production rejects a missing Origin, `Origin: null`, and any Origin that is neither same-host nor listed in `COUP_ALLOWED_ORIGINS`. The check runs before the upgrade.

### Cross-site request forgery on HTTP writes

A hostile page can POST to the app if the browser attaches ambient credentials.

Control: mutating methods require a matching `Origin`, or a matching `Referer` when Origin is absent. Same-host and the allowlist are the only accepted values.

### Cross-site scripting and clickjacking

If the UI ever reflects a player name into HTML, a stolen script can read hidden cards from the page.

Control: strict CSP with no `unsafe-inline` and no `unsafe-eval`. `frame-ancestors 'none'` and `X-Frame-Options: DENY` block framing. `X-Content-Type-Options: nosniff` blocks MIME confusion. The UI must ship scripts and styles as same-origin files.

### Transport downgrade and SSL stripping

A network attacker on HTTP can rewrite the table or read tokens.

Control: the proxy redirects HTTP to HTTPS. HSTS is `max-age=63072000; includeSubDomains; preload`. The app also emits HSTS in production. TLS 1.2 and 1.3 are the only nginx protocols.

### Client IP spoofing

A direct client can send `X-Forwarded-For: 198.51.100.9` and rotate the value to dodge a per-IP cap.

Control: forwarded headers are read only when the TCP peer is in `COUP_TRUSTED_PROXIES`. The proxy overwrites `X-Forwarded-For` with `$remote_addr` or `{remote_host}`. The app binds to loopback so the public internet cannot skip the proxy.

### Connection exhaustion

One address can open HTTP requests or WebSockets until the process stalls.

Control: nginx `limit_conn` caps concurrent connections per address. The app caps in-flight HTTP work and live WebSockets per client IP, plus a global ceiling. Excess work gets `429` and `Retry-After: 1`.

### Header injection and cache leaks

A shared cache that stores a player snapshot can leak hidden cards to the next visitor.

Control: the proxy and the app set the security header set on every response, including errors. Player views must stay uncached. The hardening stub is a health and echo server; the game server must keep `Cache-Control: no-store` on snapshot routes.

### Proxy and WebSocket breakage

A reverse proxy that treats `/ws` as ordinary HTTP will buffer frames or close idle tables.

Control: Caddy matches WebSocket upgrades, disables response buffering with `flush_interval -1`, and sets read and write timeouts to `0`. nginx uses `Upgrade` and `Connection` hop headers, `proxy_read_timeout 3600s`, and `proxy_buffering off`.

## Residual risk

- Rooms still die on process restart. Persistence is out of scope for this change.
- CSP cannot save a UI that puts secrets in `localStorage` and then loads a compromised same-origin script. Keep the script set small and first-party.
- Per-IP caps do not stop a botnet. They stop one noisy client from taking the table down.
- HSTS preload requires a real public domain and an operator submission. The header alone does not enroll the domain.
- Origin checks do not replace server-side session binding. The game server must still ignore a client-supplied player id.

## Verification

```bash
cargo test -p coup-hardening
```

The tests start the hardened server, read the live response headers, open WebSockets with allowed, foreign, missing, and `null` origins, exhaust the per-IP caps, prove a spoofed `X-Forwarded-For` cannot rotate the cap key, and assert the Caddy and nginx files keep the upgrade and header directives.
