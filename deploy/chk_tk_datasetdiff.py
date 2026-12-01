#!/usr/bin/env python3
"""deploy/chk_tk_datasetdiff.py — validate dataset tree comparison."""
import subprocess
import sys
import tempfile
from pathlib import Path


def run(args):
    return subprocess.run(["python3", "deploy/tk_datasetdiff.py", *args],
                          capture_output=True, text=True)


def main():
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        left = root / "left"
        right = root / "right"
        left.mkdir()
        right.mkdir()
        (left / "same.jsonl").write_text('{"a": 1}\n', encoding="utf-8")
        (right / "same.jsonl").write_text('{"a": 1}\n', encoding="utf-8")
        (left / "changed.jsonl").write_text('{"a": 1}\n', encoding="utf-8")
        (right / "changed.jsonl").write_text('{"a": 2}\n', encoding="utf-8")
        (right / "added.jsonl").write_text('{"a": 3}\n', encoding="utf-8")

        result = run([str(left), str(right)])
        assert result.returncode == 0
        assert "changed: 1" in result.stdout and "added: 1" in result.stdout
        result = run([str(left), str(right), "--fail-on-diff"])
        assert result.returncode == 1
        result = run([str(left), str(left), "--fail-on-diff"])
        assert result.returncode == 0
    print("✓ test_dataset_diff passed")


if __name__ == "__main__":
    main()
