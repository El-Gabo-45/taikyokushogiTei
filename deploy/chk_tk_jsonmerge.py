#!/usr/bin/env python3
"""deploy/chk_tk_jsonmerge.py — validate JSONL merging and dedupe."""
import subprocess
import sys
import tempfile
from pathlib import Path


def run(args):
    return subprocess.run(["python3", "deploy/tk_jsonmerge.py", *args],
                          capture_output=True, text=True)


def main():
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        (root / "a.jsonl").write_text('{"id": 1}\n{"id": 2}\n', encoding="utf-8")
        (root / "b.jsonl").write_text('{"id": 2}\n{"id": 3}\n', encoding="utf-8")
        out = root / "all.jsonl"
        result = run([str(root), "--out", str(out), "--dedupe", "line"])
        assert result.returncode == 0, result.stderr
        rows = out.read_text(encoding="utf-8").splitlines()
        assert len(rows) == 3, rows
        result = run([str(root), "--out", str(root / "byid.jsonl"),
                      "--dedupe", "field", "--field", "id"])
        assert result.returncode == 0, result.stderr
        assert len((root / "byid.jsonl").read_text(encoding="utf-8").splitlines()) == 3
        bad = root / "bad.jsonl"
        bad.write_text("{oops}\n", encoding="utf-8")
        result = run([str(bad), "--out", str(root / "bad-out.jsonl")])
        assert result.returncode != 0
        result = run([str(bad), "--out", str(root / "bad-out.jsonl"), "--skip-invalid"])
        assert result.returncode != 0  # nothing valid written
    print("✓ test_json_merge passed")


if __name__ == "__main__":
    main()
