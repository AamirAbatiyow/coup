#!/usr/bin/env python3
"""Extract timer, rate-limit, and memory constants from the live Coup sources."""

from __future__ import annotations

import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
LIMITS = ROOT / "src" / "server" / "limits.ts"
SERVER = ROOT / "src" / "server" / "index.ts"
BOT = ROOT / "src" / "bot.ts"
PROTOCOL = ROOT / "src" / "shared" / "protocol.ts"

EXPORT_RE = re.compile(
    r"export const ([A-Z0-9_]+)\s*=\s*([^;]+);",
)


def parse_ts_value(raw: str):
    text = raw.strip()
    if text in {"true", "false"}:
        return text == "true"
    numeric = text.replace("_", "")
    if re.fullmatch(r"-?\d+", numeric):
        return int(numeric)
    if text.startswith('"') and text.endswith('"'):
        return text[1:-1]
    return text


def load_limits() -> dict:
    values = {}
    for name, raw in EXPORT_RE.findall(LIMITS.read_text()):
        values[name] = parse_ts_value(raw)
    # Derived exports reference other constants.
    if values.get("MAX_PENDING_TASKS") == "MAX_PENDING_CLIENT_TASKS + MAX_PENDING_INTERNAL_TASKS":
        values["MAX_PENDING_TASKS"] = (
            values["MAX_PENDING_CLIENT_TASKS"] + values["MAX_PENDING_INTERNAL_TASKS"]
        )
    if values.get("MATCH_CLOCK_WINDOWS") == "MAX_AFK_MATCH_WINDOWS":
        values["MATCH_CLOCK_WINDOWS"] = values["MAX_AFK_MATCH_WINDOWS"]
    return values


def must_contain(path: Path, needle: str) -> None:
    if needle not in path.read_text():
        raise SystemExit(f"{path} is missing required fragment: {needle}")


def extract() -> dict:
    limits = load_limits()
    required = [
        "DEFAULT_RESPONSE_TIMEOUT_MS",
        "DEFAULT_BOT_DELAY_MS",
        "MAX_SEATS",
        "MAX_SPECTATORS",
        "RATE_BUCKET_CAPACITY",
        "RATE_REFILL_PER_SEC",
        "MAX_PENDING_CLIENT_TASKS",
        "MAX_PENDING_INTERNAL_TASKS",
        "MAX_PENDING_TASKS",
        "MAX_PROCESSED_COMMANDS",
        "MAX_LOG_LINES",
        "HTTP_BODY_MAX_BYTES",
        "MAX_AFK_MATCH_WINDOWS",
        "MATCH_CLOCK_WINDOWS",
    ]
    missing = [name for name in required if name not in limits]
    if missing:
        raise SystemExit(f"limits.ts missing {missing}")

    must_contain(SERVER, "room.phaseVersion !== scheduledVersion")
    must_contain(SERVER, "windowDeadlineMs")
    must_contain(SERVER, "takeToken(")
    must_contain(SERVER, "MAX_PROCESSED_COMMANDS")
    must_contain(SERVER, "MATCH_CLOCK_WINDOWS")
    must_contain(BOT, "state.treasury === 0")
    must_contain(PROTOCOL, 'z.literal("challenge")')
    must_contain(PROTOCOL, 'z.literal("block")')
    must_contain(PROTOCOL, 'z.literal("returnCards")')
    must_contain(PROTOCOL, 'z.literal("reveal")')

    timeout_ms = limits["DEFAULT_RESPONSE_TIMEOUT_MS"]
    extracted = {
        "responseTimeoutMs": timeout_ms,
        "botDelayMs": limits["DEFAULT_BOT_DELAY_MS"],
        "maxSeats": limits["MAX_SEATS"],
        "maxSpectators": limits["MAX_SPECTATORS"],
        "rateBucketCapacity": limits["RATE_BUCKET_CAPACITY"],
        "rateRefillPerSec": limits["RATE_REFILL_PER_SEC"],
        "maxPendingClientTasks": limits["MAX_PENDING_CLIENT_TASKS"],
        "maxPendingInternalTasks": limits["MAX_PENDING_INTERNAL_TASKS"],
        "maxPendingTasks": limits["MAX_PENDING_TASKS"],
        "maxProcessedCommands": limits["MAX_PROCESSED_COMMANDS"],
        "maxLogLines": limits["MAX_LOG_LINES"],
        "httpBodyMaxBytes": limits["HTTP_BODY_MAX_BYTES"],
        "maxAfkMatchWindows": limits["MAX_AFK_MATCH_WINDOWS"],
        "matchClockWindows": limits["MATCH_CLOCK_WINDOWS"],
        "matchClockMs": limits["MATCH_CLOCK_WINDOWS"] * timeout_ms,
        "reconnectGraceFollowsWindow": bool(limits.get("RECONNECT_GRACE_FOLLOWS_WINDOW", True)),
        "windows": [
            "awaitAction",
            "awaitActionChallenge",
            "awaitBlock",
            "awaitBlockChallenge",
            "awaitProve",
            "awaitLoseInfluence",
            "awaitExchange",
        ],
        "sources": {
            "limits": str(LIMITS.relative_to(ROOT)),
            "server": str(SERVER.relative_to(ROOT)),
            "bot": str(BOT.relative_to(ROOT)),
        },
    }
    return extracted


def main() -> None:
    data = extract()
    out = Path(__file__).resolve().parent / "constants.json"
    out.write_text(json.dumps(data, indent=2) + "\n")
    print(json.dumps(data, indent=2))


if __name__ == "__main__":
    main()
