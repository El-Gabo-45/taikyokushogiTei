#!/usr/bin/env python3
"""deploy/chk_tk_refresher.py — test teacher refresh."""
import subprocess
import sys
import tempfile
from pathlib import Path


def main():
    tool = Path(__file__).resolve().with_name("tk_refresher.py")
    with tempfile.TemporaryDirectory() as tmp:
        result = subprocess.run(
            [sys.executable, str(tool), "--games", tmp, "--iterations", "1"],
            cwd=tmp, capture_output=True, text=True,
        )
    if result.returncode != 0:
        print("✗ teacher_refresh failed")
        print(result.stderr)
        sys.exit(1)
    print("✓ test_teacher_refresh passed")


if __name__ == "__main__":
    main()
