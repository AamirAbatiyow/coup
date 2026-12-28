#!/usr/bin/env python3
"""Run every Z3 proof in the timing-bounds suite."""

from __future__ import annotations

import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import command_queue
import match_length
import mutation_race
import timer_race
import window_duration


def main() -> None:
    observed = None
    if len(sys.argv) > 1:
        observed = int(sys.argv[1])
    window_duration.main()
    command_queue.main()
    timer_race.main()
    mutation_race.main()
    match_length.main(observed)
    print("SMT SUITE PASS")


if __name__ == "__main__":
    main()
