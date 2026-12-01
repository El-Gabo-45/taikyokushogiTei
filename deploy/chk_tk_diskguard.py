#!/usr/bin/env python3
"""deploy/chk_tk_diskguard.py — validate disk thresholds."""
import subprocess
import sys
import tempfile


def run(args):
    return subprocess.run(["python3", "deploy/tk_diskguard.py", *args],
                          capture_output=True, text=True)


def main():
    with tempfile.TemporaryDirectory() as tmp:
        result = run([tmp, "--min-free-gb", "0"])
        assert result.returncode == 0, result.stderr
        result = run([tmp, "--min-free-gb", "1000000"])
        assert result.returncode == 1
        result = run([tmp, "--sizes", "2", "--min-free-gb", "0", "--json"])
        assert result.returncode == 0, result.stderr
        assert "largest" in result.stdout
        result = run([tmp + "-missing", "--min-free-gb", "0"])
        assert result.returncode == 1
    print("✓ test_disk_guard passed")


if __name__ == "__main__":
    main()
