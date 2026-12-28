# Formal WebSocket protocol and auth-token verification

This suite models the real Coup multiplayer server in `src/server/index.ts` and
checks authentication, seat ownership, and anti-spoofing properties against an
active Dolev-Yao attacker.

## Run

```bash
bash formal/security-protocol/run.sh
```

The runner installs ProVerif when possible, falls back to the Z3 model if
needed, extracts auth predicates from the real sources, proves the honest
model, checks that mutants are caught, and drives adversarial WebSocket
clients against the live server.

See `REPORT.md` for the properties, assumptions, and residual risks.
