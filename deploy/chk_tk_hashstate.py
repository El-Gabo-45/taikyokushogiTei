#!/usr/bin/env python3
"""deploy/chk_tk_hashstate.py — validate reproducible tree hashing."""
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path


def run(args):
    return subprocess.run(["python3", "deploy/tk_hashstate.py", *args],
                          capture_output=True, text=True)


def main():
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        (root / "a.txt").write_text("one", encoding="utf-8")
        (root / "b.txt").write_text("two", encoding="utf-8")
        first = run([str(root), "--json"])
        assert first.returncode == 0, first.stderr
        digest = json.loads(first.stdout)["digest"]
        again = run([str(root), "--json"])
        assert json.loads(again.stdout)["digest"] == digest

        (root / "ignored.log").write_text("x", encoding="utf-8")
        assert json.loads(run([str(root), "--json"]).stdout)["digest"] != digest
        same = run([str(root), "--json", "--ignore", "*.log"])
        assert json.loads(same.stdout)["digest"] == digest

        current = json.loads(run([str(root), "--json"]).stdout)["digest"]
        result = run([str(root), "--expect", "deadbeef"])
        assert result.returncode == 1
        result = run([str(root), "--expect", current[:8]])
        assert result.returncode == 0
        out = root / "STATE.sha256"
        run([str(root), "--write", str(out)])
        assert out.read_text(encoding="utf-8").startswith(current)
    print("✓ test_hash_state passed")


if __name__ == "__main__":
    main()
