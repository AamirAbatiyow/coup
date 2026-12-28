#!/usr/bin/env python3
"""Bind the formal model to the real Coup server sources.

The ProVerif model is only meaningful if the implementation still contains
the auth checks that the model assumes. This extractor fails closed when a
required predicate is missing.
"""

from __future__ import annotations

import argparse
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parents[3]
SERVER = ROOT / "src" / "server" / "index.ts"
PROTOCOL = ROOT / "src" / "shared" / "protocol.ts"
SNAPSHOT = ROOT / "src" / "shared" / "snapshot.ts"

REQUIRED_SERVER = [
    ("token issued with crypto.randomBytes(24)", "randomBytes(24).toString(\"hex\")"),
    ("sessions map is the auth store", "const sessions = new Map<string, Session>()"),
    ("hello looks up the presented token", "sessions.get(message.data.sessionToken)"),
    ("unknown token is rejected", 'code: "unauthorized", message: "Unknown session"'),
    ("socket is bound to the looked-up session", "bound.session = session"),
    ("commands require a prior hello", 'message: "Hello first"'),
    ("room comes from the session, not the client", "rooms.get(session.roomCode)"),
    ("spectators cannot act", 'session.role !== "player"'),
    ("spectator rejection is forbidden", 'message: "Spectators cannot act"'),
    ("claimed playerId must match the session", "claimedId !== session.occupantId"),
    ("spoofed playerId is rejected", 'code: "spoofed_player"'),
    (
        "engine apply uses session occupant, not claimed id",
        "      const result = applySeatCommand(\n        room,\n        session.occupantId,\n        asCommand(data.command),\n      );",
    ),
    ("host actions use session occupant", "session.occupantId !== room.hostId"),
    ("snapshots are built from RoomView", "function roomView(room: Room): RoomView"),
    ("RoomView seats omit tokens", "connected: seat.connected"),
    ("hello binds room from the session record", "const room = rooms.get(session.roomCode);"),
]

REQUIRED_PROTOCOL = [
    ("hello carries sessionToken only", "sessionToken: z.string().min(16).max(128)"),
    ("command playerId is optional and not authoritative", "playerId: PlayerIdSchema.optional()"),
    ("client messages are a closed schema", "export const ClientMessageSchema"),
]

REQUIRED_SNAPSHOT = [
    ("RoomView seat type has no token field", "bot: boolean;\n  }>;"),
    ("snapshot builder takes RoomView", "room: RoomView"),
    ("player snapshots are viewer-scoped", 'role: "player" | "spectator"'),
]

FORBIDDEN_SNAPSHOT = [
    "sessionToken",
    "seat.token",
    "spectator.token",
]


def read(path: pathlib.Path) -> str:
    if not path.is_file():
        raise SystemExit(f"missing source file: {path}")
    return path.read_text(encoding="utf8")


def check_contains(label: str, haystack: str, needle: str, failures: list[str]) -> None:
    if needle not in haystack:
        failures.append(f"MISSING {label}: expected to find {needle!r}")


def extract(server: str, protocol: str, snapshot: str) -> list[str]:
    failures: list[str] = []
    for label, needle in REQUIRED_SERVER:
        check_contains(label, server, needle, failures)
    for label, needle in REQUIRED_PROTOCOL:
        check_contains(label, protocol, needle, failures)
    for label, needle in REQUIRED_SNAPSHOT:
        check_contains(label, snapshot, needle, failures)
    for needle in FORBIDDEN_SNAPSHOT:
        if needle in snapshot:
            failures.append(f"LEAK snapshot.ts contains {needle!r}")
    room_view = snapshot.split("export type RoomView", 1)[-1].split("function namesOf", 1)[0]
    if "token" in room_view:
        failures.append("LEAK RoomView still mentions token")
    snapshot_type = snapshot.split("export type TableSnapshot", 1)[-1].split("export type RoomView", 1)[0]
    if "token" in snapshot_type or "sessionToken" in snapshot_type:
        failures.append("LEAK TableSnapshot mentions token")
    if "sessions.delete" in server:
        # Not a failure: revocation would be stronger. Recorded by caller.
        pass
    return failures


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--server", type=pathlib.Path, default=SERVER)
    parser.add_argument("--protocol", type=pathlib.Path, default=PROTOCOL)
    parser.add_argument("--snapshot", type=pathlib.Path, default=SNAPSHOT)
    args = parser.parse_args()

    server = read(args.server)
    protocol = read(args.protocol)
    snapshot = read(args.snapshot)
    failures = extract(server, protocol, snapshot)

    print("EXTRACT auth predicates from real sources")
    print(f"  server   {args.server}")
    print(f"  protocol {args.protocol}")
    print(f"  snapshot {args.snapshot}")
    print(f"  sessions.delete present: {'yes' if 'sessions.delete' in server else 'no'}")
    print(f"  token rotation present: {'yes' if 'newToken()' in server and 'sessions.delete' in server else 'no'}")

    if failures:
        print("EXTRACT FAIL")
        for item in failures:
            print(f"  {item}")
        return 1
    print("EXTRACT PASS: real server still implements the modeled auth checks")
    return 0


if __name__ == "__main__":
    sys.exit(main())
