#!/usr/bin/env python3
"""Repeat a benchmark binary and report stable statistics (or A/B two builds).

The release examples print one `label: <time> us/call` (or `/call`) row per
metric. One noisy run can be off by 2x on a busy machine, so this script runs
the program several times, optionally pins it with `taskset`, and reports the
median plus min/max per metric. It is the automated form of the ad-hoc timing
loops that used to be retyped for every optimization.

Usage:
  scripts/bench_stat.py --example microbench --runs 9 --cpu 2
  scripts/bench_stat.py --example nnue_speed --runs 9 --cpu 2 -- nets/experimental-v1.tkn
  scripts/bench_stat.py --example bench_nps --runs 5
  scripts/bench_stat.py --compare /tmp/before /tmp/after --runs 9 --cpu 2

Exit status is non-zero if the benchmark itself fails.
"""

from __future__ import annotations

import argparse
import re
import shutil
import statistics
import subprocess
import sys
from pathlib import Path

# Normalise every time unit to microseconds.
TIME_SCALE = {"ns": 1e-3, "us": 1.0, "\u00b5s": 1.0, "\u03bcs": 1.0, "ms": 1e3, "s": 1e6}
_TIME_UNIT = r"(?P<unit>ms|ns|\u00b5s|\u03bcs|us|s)"

# `label: 1.23 us/call` (microbench, nnue_speed) ...
_COLON_RE = re.compile(rf"^\s*(?P<key>[^:]+?)\s*:\s*(?P<val>\d+(?:\.\d+)?)\s*{_TIME_UNIT}\b")
# ... and `label   1.23 us/call  (iters)` (bench_nps component rows). The
# `/call` suffix is required so perft's `0.018s` is not mistaken for a metric.
_SPACED_RE = re.compile(
    rf"^\s*(?P<key>\S.*?)\s{{2,}}(?P<val>\d+(?:\.\d+)?)\s*{_TIME_UNIT}\s*/\s*call\b"
)


def parse_row(line: str) -> tuple[str, float] | None:
    for pattern in (_COLON_RE, _SPACED_RE):
        match = pattern.match(line)
        if match is None:
            continue
        key = " ".join(match.group("key").split())
        value = float(match.group("val")) * TIME_SCALE[match.group("unit")]
        return key, value
    return None


def run_once(command: list[str], timeout: float) -> dict[str, float]:
    proc = subprocess.run(command, capture_output=True, text=True, timeout=timeout)
    if proc.returncode != 0:
        sys.stderr.write(proc.stdout)
        sys.stderr.write(proc.stderr)
        raise SystemExit(f"benchmark failed ({proc.returncode}): {' '.join(command)}")
    metrics: dict[str, float] = {}
    for line in proc.stdout.splitlines():
        row = parse_row(line)
        if row is not None:
            metrics[row[0]] = row[1]  # last value wins within one execution
    return metrics


def collect(command: list[str], runs: int, timeout: float) -> dict[str, list[float]]:
    samples: dict[str, list[float]] = {}
    for run in range(1, runs + 1):
        print(f"\r  run {run}/{runs} ...", end="", file=sys.stderr, flush=True)
        for key, value in run_once(command, timeout).items():
            samples.setdefault(key, []).append(value)
    print("\r" + " " * 32 + "\r", end="", file=sys.stderr)
    return samples


def build_command(args: argparse.Namespace, program_args: list[str]) -> list[str]:
    if args.bin:
        binary = Path(args.bin)
    else:
        cargo = ["cargo", "build"]
        cargo += ["--release"] if not args.debug else []
        cargo += ["--example", args.example]
        print(f"$ {' '.join(cargo)}", file=sys.stderr)
        subprocess.run(cargo, check=True)
        profile = "debug" if args.debug else "release"
        binary = Path("target") / profile / "examples" / args.example
    command = [str(binary), *program_args]
    if args.cpu:
        if shutil.which("taskset") is None:
            print("warning: taskset not found; running unpinned", file=sys.stderr)
        else:
            command = ["taskset", "-c", args.cpu, *command]
    return command


def print_summary(samples: dict[str, list[float]]) -> None:
    print(f"\n{'metric':<34} {'median':>10} {'min':>10} {'max':>10} {'n':>4}   (us)")
    print("-" * 76)
    for key, values in samples.items():
        print(
            f"{key:<34} {statistics.median(values):>10.3f} {min(values):>10.3f} "
            f"{max(values):>10.3f} {len(values):>4}"
        )


def print_comparison(
    label_a: str,
    a: dict[str, list[float]],
    label_b: str,
    b: dict[str, list[float]],
) -> None:
    keys = list(dict.fromkeys([*a, *b]))
    print(f"\n{'metric':<30} {label_a:>12} {label_b:>12} {'delta':>10}   (us)")
    print("-" * 78)
    for key in keys:
        if key in a and key in b:
            before = statistics.median(a[key])
            after = statistics.median(b[key])
            delta = (after - before) / before * 100.0 if before else float("nan")
            print(f"{key:<30} {before:>12.3f} {after:>12.3f} {delta:>9.1f}%")
        elif key in a:
            print(f"{key:<30} {statistics.median(a[key]):>12.3f} {'-':>12} {'-':>10}")
        else:
            print(f"{key:<30} {'-':>12} {statistics.median(b[key]):>12.3f} {'-':>10}")


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Repeat a benchmark and report median/min/max, or A/B two binaries."
    )
    source = parser.add_mutually_exclusive_group()
    source.add_argument("--example", help="release example to build and run (e.g. microbench)")
    source.add_argument("--bin", help="already-built benchmark binary")
    parser.add_argument(
        "--compare",
        nargs=2,
        metavar=("A", "B"),
        help="A/B two binaries and report the per-metric delta",
    )
    parser.add_argument("--runs", type=int, default=9, help="executions per binary (default 9)")
    parser.add_argument("--cpu", help="taskset CPU list, e.g. 2 or 2-3 (default: no pinning)")
    parser.add_argument("--debug", action="store_true", help="build the debug profile instead of release")
    parser.add_argument("--timeout", type=float, default=3600.0, help="per-run timeout in seconds")
    args, program_args = parser.parse_known_args()
    if program_args and program_args[0] == "--":
        program_args = program_args[1:]

    if args.runs < 1:
        parser.error("--runs must be >= 1")
    if not (args.example or args.bin or args.compare):
        parser.error("pass --example NAME, --bin PATH or --compare A B")

    if args.compare:
        if args.example or args.bin:
            parser.error("--compare cannot be combined with --example/--bin")
        first, second = (Path(path) for path in args.compare)
        commands = []
        for binary in (first, second):
            command = [str(binary), *program_args]
            if args.cpu and shutil.which("taskset"):
                command = ["taskset", "-c", args.cpu, *command]
            commands.append(command)
        print(f"$ {' '.join(commands[0])}", file=sys.stderr)
        a = collect(commands[0], args.runs, args.timeout)
        print(f"$ {' '.join(commands[1])}", file=sys.stderr)
        b = collect(commands[1], args.runs, args.timeout)
        print_comparison(first.name, a, second.name, b)
        return 0

    command = build_command(args, program_args)
    print(f"$ {' '.join(command)}", file=sys.stderr)
    print_summary(collect(command, args.runs, args.timeout))
    return 0


if __name__ == "__main__":
    sys.exit(main())
