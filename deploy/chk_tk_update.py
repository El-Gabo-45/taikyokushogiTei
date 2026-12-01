#!/usr/bin/env python3
"""deploy/chk_tk_update.py — test the engine update checker contract.

Updates are intentionally unavailable until a real manifest is configured,
so the contract is a clear, non-zero refusal for both --check and --apply.
"""
import subprocess
import sys
from pathlib import Path

TOOL = Path(__file__).resolve().parent / "tk_update.py"


def run(*args):
    return subprocess.run([sys.executable, str(TOOL), *args],
                          capture_output=True, text=True)


def main():
    for flag in ("--check", "--apply"):
        result = run(flag)
        assert result.returncode != 0, flag
        assert "automatic updates are unavailable" in result.stderr, result.stderr

    result = run()
    assert result.returncode != 0
    assert "choose --check or --apply" in result.stderr
    print("✓ test_engine_updates passed")


if __name__ == "__main__":
    main()
