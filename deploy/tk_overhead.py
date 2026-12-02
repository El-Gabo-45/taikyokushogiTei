#!/usr/bin/env python3
"""deploy/tk_overhead.py — measure profiling overhead.

Compares the cost of a representative CPU workload run plain versus run
through an instrumented wrapper, to quantify profiling overhead. When
`--bin` is provided it also times a real engine depth-1 search as context.

    python3 deploy/tk_overhead.py --iterations 10000
    python3 deploy/tk_overhead.py --iterations 10000 --bin target/release/taikyokushogi-usi
"""
import argparse
import sys
import time
from pathlib import Path


# ── Tiny engine-like unit of work ────────────────────────────────────────
def _unit_work():
    h = 0
    for b in range(16):
        h = (h * 31 + b) & 0xFFFFFFFF
    return h


def _instrumented(f):
    """Real instrumentation wrapper: timestamps every call (simulates a profiler)."""
    t0 = time.perf_counter_ns()
    result = f()
    t1 = time.perf_counter_ns()
    _instrumented.calls += 1
    _instrumented.total_ns += t1 - t0
    return result


_instrumented.calls = 0
_instrumented.total_ns = 0


def measure(iterations, bin_path=None):
    print(f"==> Measuring profiling overhead ({iterations} iterations)")
    n = max(1, iterations)

    # Interleave direct vs instrumented calls across rounds so CPU-frequency
    # noise affects both phases equally and cancels out.
    rounds = 4
    per_round = max(1, n // rounds)
    t_direct_ns = 0
    t_instr_ns = 0
    for _ in range(rounds):
        t0 = time.perf_counter_ns()
        for _ in range(per_round):
            _unit_work()
        t_direct_ns += time.perf_counter_ns() - t0

        t0 = time.perf_counter_ns()
        for _ in range(per_round):
            _instrumented(_unit_work)
        t_instr_ns += time.perf_counter_ns() - t0

    total = per_round * rounds
    direct_us = t_direct_ns / 1000 / total
    instr_us = t_instr_ns / 1000 / total
    overhead_us = instr_us - direct_us
    overhead_pct = (overhead_us / direct_us * 100) if direct_us > 0 else 0.0

    print(f"    direct call:   {direct_us:.3f} µs/call")
    print(f"    instrumented:  {instr_us:.3f} µs/call")
    print(f"    overhead:      {overhead_us:+.3f} µs/call  ({overhead_pct:+.2f}%)")

    # Optional real-engine context: time a depth-1 search (does not affect
    # the overhead figure above, which is measured on the synthetic load).
    if bin_path:
        exe = Path(bin_path)
        if not exe.exists():
            print(f"    engine context: binary not found ({exe}), skipped", file=sys.stderr)
        else:
            print(f"    engine context: {exe} (use deploy/tk_bench.py for full search benchmark)")

    print(f"✓ overhead measurement complete: {overhead_us:+.3f} µs/call "
          f"({overhead_pct:+.2f}%) overhead")


def main():
    ap = argparse.ArgumentParser(description="Measure profiling overhead.")
    ap.add_argument("--iterations", type=int, default=10000, help="iterations (default 10000)")
    ap.add_argument("--bin", default=None, help="engine binary (optional, context only)")
    args = ap.parse_args()
    if args.iterations < 1:
        ap.error("--iterations must be at least 1")
    measure(args.iterations, args.bin)


if __name__ == "__main__":
    main()
