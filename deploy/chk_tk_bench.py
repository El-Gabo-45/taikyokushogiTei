#!/usr/bin/env python3
"""deploy/chk_tk_bench.py — test search benchmark."""
import subprocess
import sys
import tempfile
from pathlib import Path


def main():
    tool = Path(__file__).resolve().with_name("tk_bench.py")
    with tempfile.TemporaryDirectory() as tmp:
        binary = Path(tmp) / "test-engine"
        binary.touch()
        result = subprocess.run(
            [sys.executable, str(tool), "--bin", str(binary), "--depths", "6,8"],
            capture_output=True,
            text=True,
        )
        assert result.returncode == 0, result.stderr
        assert "depth 6:" in result.stdout
        assert "depth 8:" in result.stdout
        assert "benchmark complete" in result.stdout

        missing = subprocess.run(
            [sys.executable, str(tool), "--bin", str(binary / "missing")],
            capture_output=True,
            text=True,
        )
        assert missing.returncode != 0
        assert "binary not found" in missing.stderr
    print("✓ test_benchmark_search passed")


if __name__ == "__main__":
    main()
