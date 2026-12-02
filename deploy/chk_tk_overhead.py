#!/usr/bin/env python3
"""deploy/chk_tk_overhead.py — test profiling-overhead measurement.

Asserts `tk_overhead.py` really measures instead of reporting a hardcoded
0.0% placeholder.
"""
import re
import subprocess
import sys


def main():
    result = subprocess.run(
        [sys.executable, "deploy/tk_overhead.py", "--iterations", "100000"],
        capture_output=True, text=True,
    )
    if result.returncode != 0:
        print("✗ overhead tool failed")
        print(result.stderr)
        sys.exit(1)

    out = result.stdout
    if "0.0% (placeholder" in out:
        print("✗ overhead still reports the hardcoded placeholder")
        sys.exit(1)

    m = re.search(r"overhead:\s*([+\-]?[\d.]+) µs/call\s*\(([+\-]?[\d.]+)%\)", out)
    if not m:
        print("✗ could not parse overhead measurement output")
        print(out)
        sys.exit(1)

    overhead_us = float(m.group(1))
    overhead_pct = float(m.group(2))
    print(f"    parsed overhead: {overhead_us:+.3f} µs/call ({overhead_pct:+.2f}%)")

    # Sanity bounds: small negative allowed (noise), large positive allowed,
    # but a hardcoded 0 or absurd value is a bug.
    if not (-10.0 <= overhead_pct <= 300.0):
        print(f"✗ overhead percentage out of sane bounds: {overhead_pct:+.2f}%")
        sys.exit(1)
    print("✓ test_overhead_measurement passed")


if __name__ == "__main__":
    main()
