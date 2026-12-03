#!/usr/bin/env python3
"""Verify the NNUE scope report discovers real test sources."""
import subprocess
import sys
from pathlib import Path

TOOL = Path(__file__).resolve().with_name("tk_nnuescope.py")


def main():
    result = subprocess.run(
        [sys.executable, str(TOOL)], capture_output=True, text=True,
    )
    assert result.returncode == 0, result.stderr
    assert "Rust evaluator:" in result.stdout, result.stdout
    assert "Python training/export:" in result.stdout, result.stdout
    assert "tests present" in result.stdout, result.stdout
    print("✓ test_nnuescope_sources passed")


if __name__ == "__main__":
    main()
