#!/usr/bin/env python3
"""Run the portable and SIMD backend benchmark matrix.

Examples:
  scripts/bench_simd_matrix.py --runs 9
  scripts/bench_simd_matrix.py --example server_bench --iterations 20 --runs 5

The backend override is diagnostic only. Normal engine dispatch remains
runtime-detected when SIMD_FORCE is unset.
"""

from __future__ import annotations

import argparse
import os
import subprocess
import sys


PROFILES = ("scalar", "sse2", "sse41", "sse", "avx", "avx2", "avx512", "native")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--example", default="microbench")
    parser.add_argument("--runs", type=int, default=9)
    parser.add_argument("--iterations", type=int, default=20)
    parser.add_argument("profiles", nargs="*", choices=PROFILES, default=list(PROFILES))
    args = parser.parse_args()
    if args.runs < 1 or args.iterations < 1:
        parser.error("--runs and --iterations must be positive")

    for profile in args.profiles:
        target = f"bench-{profile}"
        command = [
            "make",
            target,
            f"BENCH={args.example}",
            f"BENCH_RUNS={args.runs}",
        ]
        if args.example == "server_bench":
            command.append(f"API_BENCH_ITERS={args.iterations}")
        print(f"\n=== {profile} ({args.example}) ===", flush=True)
        result = subprocess.run(command, env=os.environ.copy())
        if result.returncode:
            return result.returncode
    return 0


if __name__ == "__main__":
    sys.exit(main())
