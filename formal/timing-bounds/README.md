# Timing, rate-limit, and DoS bound verification

This suite checks the Coup multiplayer server's timers, reconnect grace, token-bucket rate limit, and per-room memory caps.

It extracts constants from `src/server/limits.ts` and the live timeout path, then:

- proves window, queue, race, and match-length properties in Z3
- model-checks a TLA+ timed-transition system with TLC
- mutates away atomic phase-version checking and reconnect-stable deadlines
- replays AFK, disconnect, reconnect, race, and flood probes against the real server

```bash
formal/timing-bounds/run.sh
```

See `REPORT.md` for the inspected implementation, bounds, and mutation results.
