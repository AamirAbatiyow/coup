# Formal security protocol report

Suite: `formal/security-protocol/`  
Implementation under test: `src/server/index.ts`, `src/shared/protocol.ts`, `src/shared/snapshot.ts`  
Prover: ProVerif 2.05 (Dolev-Yao), with an independent Z3 bounded model  
Live checks: adversarial WebSocket clients against `startServer()`

## Verdict

The five application-level properties hold for the current server, under the transport assumption below.

| ID | Property | Result |
| --- | --- | --- |
| P1 | Seat hijack / `playerId` impersonation | Holds |
| P2 | Forged or cross-room reconnect tokens | Holds |
| P3 | Spectator privilege escalation | Holds |
| P4 | Cross-room message injection | Holds |
| P5 | Reconnect token leak in room broadcasts | Holds |

No application-level auth bypass was found in the real join, hello, seat-binding, or command path. Two residual risks are real and reproducible: bearer tokens are never revoked, and the Node process itself speaks cleartext HTTP/WS.

## What the real code does

Inspected behavior, which the models follow:

1. `POST /api/rooms`, `/join`, and `/spectate` mint `randomBytes(24)` hex tokens and store `sessions[token] = { roomCode, occupantId, role }`.
2. A WebSocket client must send `hello` with that token. Unknown tokens get `unauthorized`.
3. The socket is bound to the looked-up session. Later messages do not take identity or room from the client.
4. Commands require a prior hello. `session.role !== "player"` rejects every spectator action, including `start`, `addBot`, and `command`.
5. Optional `command.playerId` must equal `session.occupantId` or the server returns `spoofed_player`. `applySeatCommand` always uses `session.occupantId`.
6. Room lookup uses `session.roomCode`. A token issued for room A cannot select room B.
7. Broadcasts use `roomView()`, which copies seat id/name/connected/bot and omits `token`. Snapshots never include `sessionToken`.

`src/extract_auth.py` fails the suite if any of those predicates disappear from the sources.

## Threat model

Active Dolev-Yao attacker:

- Controls the public channel, replays ciphertexts, and opens its own sockets.
- Knows public room codes and occupant ids from snapshots.
- Holds its own seated player and spectator tokens.
- Does not start with honest reconnect tokens.

Honest `hello` frames are modeled as public-key encrypted, which is the WSS/HTTPS deployment assumption. Occupant ids stay public.

The attacker may try to:

- Bind a forged token or a truncated token.
- Send commands before hello.
- Claim another player's `playerId`.
- Act with a spectator session.
- Replay a room-A token and inject commands into room B.
- Read tokens out of welcome, snapshot, or error frames.

## Formal results

Honest ProVerif model `models/coup_auth.pv`:

```
RESULT not attacker(tP1[]) is true.
RESULT not attacker(tP2[]) is true.
RESULT not attacker(tS1[]) is true.
RESULT not attacker(tR2[]) is true.
RESULT event(Bound(...)) ==> event(Issued(...)) is true.
RESULT event(PlayerAct(r,p1)) ==> event(HonestAct(r,p1)) is true.
RESULT event(PlayerAct(r,p2)) ==> event(HonestAct(r,p2)) is true.
RESULT event(PlayerAct(r,pR2)) ==> event(HonestAct(r,pR2)) is true.
RESULT not event(SpectatorAct(...)) is true.
RESULT event(Issued(...,rA,...)) && event(Bound(...,rB,...)) ==> rA = rB is true.
RESULT not event(PlayerAct(r1,pR2)) is true.
RESULT not event(PlayerAct(r2,p1)) is true.
RESULT not event(PlayerAct(r2,p2)) is true.
RESULT event(PlayerAct(r,o)) ==> event(Seated(r,o,player)) is true.
```

Z3 bounded search (`src/dy_z3.py`, 8 steps) found no attack trace against the same five properties.

## Mutation proof

The verifier catches a broken auth check. Each mutant makes at least one query false:

| Mutant | Broken check | Caught by |
| --- | --- | --- |
| `coup_auth_mutant_trust_claimed_id.pv` | Apply `claimed` playerId | P1 correspondence false |
| `coup_auth_mutant_no_token_check.pv` | Hello skips `sessions.get` | Bound ⇏ Issued, P1 false |
| `coup_auth_mutant_spectator_acts.pv` | Drop spectator role gate | SpectatorAct reachable |
| `coup_auth_mutant_broadcast_token.pv` | Snapshot includes tokens | `attacker(tP1)` / `attacker(tP2)` |
| `coup_auth_mutant_cross_room.pv` | Client chooses room | Token binds across rooms |

`src/source_mutation.py` also deletes each real source predicate and confirms the extractor fails closed.

Z3 repeats the same mutant set and finds an attack trace for every broken check.

## Live adversarial tests

`test/adversarial.ts` boots the real server and confirms:

- Forged hello and pre-hello commands are rejected.
- `playerId` spoofing does not change the victim's coins.
- Spectators cannot `start`, `addBot`, or `command`.
- A room-A token stays bound to room A; room-B coins stay unchanged.
- Welcome/snapshot/error frames contain no reconnect tokens.
- Owner reconnect works; a forged replay does not.

## Residual risks

These are genuine gaps in the current implementation. They sit outside the five application-level properties, and they are reported rather than patched in this change.

### R1. Session tokens are never revoked

`sessions` is insert-only. There is no `sessions.delete`, logout, kick, or token rotation. A reconnect token remains a bearer credential until process restart.

Executable reproducer: `test/adversarial.ts` case `residual-leaked-token`. After the guest disconnects, a second client that presents the guest token is welcomed as the guest occupant.

Impact: XSS, log leakage, or a stolen `localStorage` value is enough to take the seat. P1–P5 still hold against an attacker who does not possess the token.

### R2. The app server does not terminate TLS

`startServer` speaks HTTP and WS. ProVerif model `models/coup_auth_cleartext.pv` sends `hello(token)` in cleartext and reports:

```
RESULT not attacker(tP1[]) is false.
```

A network attacker who can read the wire learns the reconnect token and can then impersonate the seat. Deployments need HTTPS/WSS in front of this process. The honest proofs assume that confidentiality.

## How to reproduce

```bash
bash formal/security-protocol/run.sh
```

CI: `.github/workflows/security-protocol.yml`.
