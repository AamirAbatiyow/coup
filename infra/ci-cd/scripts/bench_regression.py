#!/usr/bin/env python3
"""Run the CI bench binary and fail when median ns/op regresses past the baseline."""

from __future__ import annotations

import argparse
import json
import os
import statistics
import subprocess
import sys
from pathlib import Path


BENCH_LINE_PREFIX = "BENCH "


def repo_paths() -> tuple[Path, Path, Path]:
    script = Path(__file__).resolve()
    ci_cd = script.parent.parent
    repo = ci_cd.parent.parent
    return repo, ci_cd, ci_cd / "baselines" / "bench-baseline.json"


def parse_bench_output(text: str) -> dict[str, float]:
    metrics: dict[str, float] = {}
    for raw in text.splitlines():
        line = raw.strip()
        if not line.startswith(BENCH_LINE_PREFIX):
            continue
        fields = {}
        for part in line[len(BENCH_LINE_PREFIX) :].split():
            if "=" not in part:
                continue
            key, value = part.split("=", 1)
            fields[key] = value
        name = fields.get("name")
        ns = fields.get("ns_per_op")
        if not name or ns is None:
            raise SystemExit(f"malformed BENCH line: {line}")
        metrics[name] = float(ns)
    if not metrics:
        raise SystemExit("bench binary produced no BENCH lines")
    return metrics


def run_bench(binary: Path, samples: int) -> dict[str, float]:
    collected: dict[str, list[float]] = {}
    for i in range(samples):
        proc = subprocess.run(
            [str(binary)],
            check=False,
            capture_output=True,
            text=True,
        )
        if proc.returncode != 0:
            sys.stderr.write(proc.stdout)
            sys.stderr.write(proc.stderr)
            raise SystemExit(f"bench binary failed on sample {i + 1} (exit {proc.returncode})")
        metrics = parse_bench_output(proc.stdout)
        for name, value in metrics.items():
            collected.setdefault(name, []).append(value)
    return {name: statistics.median(values) for name, values in collected.items()}


def load_baseline(path: Path) -> dict:
    if not path.is_file():
        raise SystemExit(f"missing baseline: {path}")
    with path.open(encoding="utf-8") as fh:
        data = json.load(fh)
    if "metrics" not in data:
        raise SystemExit(f"baseline {path} is missing metrics")
    return data


def compare(current: dict[str, float], baseline: dict, max_ratio: float) -> list[str]:
    failures: list[str] = []
    base_metrics = baseline["metrics"]
    for name, base in base_metrics.items():
        if name not in current:
            failures.append(f"{name}: missing from current bench run")
            continue
        base_ns = float(base["ns_per_op"] if isinstance(base, dict) else base)
        if base_ns <= 0:
            failures.append(f"{name}: baseline ns_per_op must be > 0")
            continue
        ratio = current[name] / base_ns
        status = "ok" if ratio <= max_ratio else "REGRESSION"
        print(
            f"{name}: current={current[name]:.3f} ns/op "
            f"baseline={base_ns:.3f} ns/op ratio={ratio:.3f} "
            f"limit={max_ratio:.3f} {status}"
        )
        if ratio > max_ratio:
            failures.append(
                f"{name}: {current[name]:.3f} ns/op is {ratio:.3f}x baseline "
                f"{base_ns:.3f} (limit {max_ratio:.3f}x)"
            )
    return failures


def write_report(path: Path, payload: dict) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("w", encoding="utf-8") as fh:
        json.dump(payload, fh, indent=2)
        fh.write("\n")


def build_bench_binary(ci_cd: Path) -> Path:
    crate = ci_cd / "substrate" / "rust"
    subprocess.run(
        ["cargo", "build", "--release", "--bin", "coup-bench"],
        cwd=crate,
        check=True,
    )
    binary = crate / "target" / "release" / "coup-bench"
    if not binary.is_file():
        raise SystemExit(f"bench binary not found: {binary}")
    return binary


def main() -> int:
    repo, ci_cd, default_baseline = repo_paths()
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--baseline", type=Path, default=Path(os.environ.get("BENCH_BASELINE_PATH", default_baseline)))
    parser.add_argument(
        "--max-ratio",
        type=float,
        default=float(os.environ.get("BENCH_MAX_REGRESSION_RATIO", "0") or 0),
        help="Allowed current/baseline ratio. 0 means use the baseline file value.",
    )
    parser.add_argument("--samples", type=int, default=int(os.environ.get("BENCH_SAMPLES", "7")))
    parser.add_argument("--update-baseline", action="store_true")
    parser.add_argument(
        "--report",
        type=Path,
        default=Path(os.environ.get("BENCH_REPORT_PATH", repo / "dist" / "bench-report.json")),
    )
    parser.add_argument("--self-test", action="store_true", help="Prove the gate fails on a fake faster baseline")
    args = parser.parse_args()

    binary = build_bench_binary(ci_cd)
    current = run_bench(binary, max(1, args.samples))

    if args.update_baseline:
        payload = {
            "version": 1,
            "max_regression_ratio": 2.50,
            "metrics": {
                name: {"ns_per_op": value, "unit": "ns_per_op", "higher_is_worse": True}
                for name, value in current.items()
            },
        }
        args.baseline.parent.mkdir(parents=True, exist_ok=True)
        with args.baseline.open("w", encoding="utf-8") as fh:
            json.dump(payload, fh, indent=2)
            fh.write("\n")
        print(f"updated baseline {args.baseline}")
        write_report(args.report, {"current": current, "baseline": payload, "updated": True})
        return 0

    baseline = load_baseline(args.baseline)
    max_ratio = args.max_ratio if args.max_ratio > 0 else float(baseline.get("max_regression_ratio", 2.50))
    failures = compare(current, baseline, max_ratio)
    report = {
        "current": current,
        "baseline": baseline,
        "max_regression_ratio": max_ratio,
        "failures": failures,
        "passed": not failures,
    }
    write_report(args.report, report)

    if args.self_test:
        fake = {
            "version": 1,
            "max_regression_ratio": 1.01,
            "metrics": {
                name: {"ns_per_op": max(value / 1000.0, 0.001), "unit": "ns_per_op"}
                for name, value in current.items()
            },
        }
        fake_failures = compare(current, fake, 1.01)
        if not fake_failures:
            print("self-test failed: regression gate did not trip on a 1000x faster fake baseline", file=sys.stderr)
            return 1
        print("self-test: regression gate correctly failed a fake baseline")

    if failures:
        print("benchmark regression gate FAILED:", file=sys.stderr)
        for item in failures:
            print(f"  - {item}", file=sys.stderr)
        return 1

    print("benchmark regression gate passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
