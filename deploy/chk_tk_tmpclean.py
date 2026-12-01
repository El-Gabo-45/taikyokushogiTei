#!/usr/bin/env python3
"""deploy/chk_tk_tmpclean.py — validate stale temp cleanup."""
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path


def run(args):
    return subprocess.run(["python3", "deploy/tk_tmpclean.py", *args],
                          capture_output=True, text=True)


def main():
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        stale = root / "old.tmp"
        keep = root / "notes.txt"
        stale.write_text("old", encoding="utf-8")
        keep.write_text("keep", encoding="utf-8")
        old = time.time() - 10 * 86400
        os.utime(stale, (old, old))
        os.utime(keep, (old, old))
        result = run([str(root), "--older-than-days", "1"])
        assert result.returncode == 0, result.stderr
        assert stale.exists(), "dry run must not delete"
        result = run([str(root), "--older-than-days", "1", "--apply"])
        assert result.returncode == 0, result.stderr
        assert not stale.exists()
        assert keep.exists()
    print("✓ test_tmp_clean passed")


if __name__ == "__main__":
    main()
