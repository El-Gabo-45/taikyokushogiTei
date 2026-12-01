#!/usr/bin/env python3
"""deploy/chk_tk_jsonl.py — validate the JSONL gate."""
import subprocess
import sys
import tempfile
from pathlib import Path


def run(args):
    return subprocess.run(["python3", "deploy/tk_jsonl.py", *args],
                          capture_output=True, text=True)


def main():
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        good = root / "good.jsonl"
        good.write_text('{"a": 1, "b": 2}\n{"a": 3, "b": 4}\n', encoding="utf-8")
        bad = root / "bad.jsonl"
        bad.write_text('{"a": 1}\nnot json\n{"b": 2}\n', encoding="utf-8")

        result = run([str(good), "--keys", "a,b"])
        assert result.returncode == 0, result.stderr
        result = run([str(bad), "--keys", "a,b"])
        assert result.returncode != 0
        assert "invalid JSON" in result.stdout and "missing key" in result.stdout
        result = run([str(good), "--keys", "missing"])
        assert result.returncode != 0
    print("✓ test_jsonl_validation passed")


if __name__ == "__main__":
    main()
