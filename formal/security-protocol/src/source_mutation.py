#!/usr/bin/env python3
"""Mutation proof against the source extractor.

Each mutant deletes or weakens one real auth check. The extractor must fail
on every mutant and pass on the unmodified sources.
"""

from __future__ import annotations

import pathlib
import sys
import tempfile

from extract_auth import PROTOCOL, SERVER, SNAPSHOT, extract, read

MUTANTS = [
    (
        "drop token lookup",
        "sessions.get(message.data.sessionToken)",
        "sessions.get('forged')",
    ),
    (
        "drop hello-first gate",
        'message: "Hello first"',
        'message: "ok"',
    ),
    (
        "drop spectator role check",
        'session.role !== "player"',
        "false",
    ),
    (
        "trust claimed playerId",
        "claimedId !== session.occupantId",
        "false",
    ),
    (
        "apply as claimed id",
        "      const result = applySeatCommand(\n        room,\n        session.occupantId,\n        asCommand(data.command),\n      );",
        "      const result = applySeatCommand(\n        room,\n        claimedId ?? session.occupantId,\n        asCommand(data.command),\n      );",
    ),
    (
        "bind room from client",
        "const room = rooms.get(session.roomCode);",
        "const room = rooms.get(String((data as { roomCode?: string }).roomCode ?? session.roomCode));",
    ),
]


def main() -> int:
    server = read(SERVER)
    protocol = read(PROTOCOL)
    snapshot = read(SNAPSHOT)

    baseline = extract(server, protocol, snapshot)
    if baseline:
        print("SOURCE MUTATION FAIL: baseline extractor already failing")
        for item in baseline:
            print(f"  {item}")
        return 1
    print("BASELINE extractor PASS")

    failed_to_catch = []
    for name, needle, replacement in MUTANTS:
        if needle not in server:
            failed_to_catch.append(f"{name}: needle not in server source")
            continue
        mutant = server.replace(needle, replacement)
        findings = extract(mutant, protocol, snapshot)
        if not findings:
            failed_to_catch.append(name)
            print(f"MUTANT SURVIVED  {name}")
        else:
            print(f"MUTANT CAUGHT    {name}  ({findings[0]})")

    leak_snapshot = snapshot.replace(
        "    bot: boolean;\n  }>;",
        "    bot: boolean;\n    token: string;\n  }>;",
        1,
    )
    leak_findings = extract(server, protocol, leak_snapshot)
    if not leak_findings:
        failed_to_catch.append("broadcast token leak")
        print("MUTANT SURVIVED  broadcast token leak")
    else:
        print(f"MUTANT CAUGHT    broadcast token leak  ({leak_findings[0]})")

    if failed_to_catch:
        print("SOURCE MUTATION FAIL")
        for item in failed_to_catch:
            print(f"  {item}")
        return 1
    print("SOURCE MUTATION PASS: extractor catches every broken auth check")
    return 0


if __name__ == "__main__":
    sys.exit(main())
