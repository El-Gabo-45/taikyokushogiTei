#!/usr/bin/env python3
"""deploy/chk_tk_jsonsample.py — validate deterministic sampling."""
import subprocess
import sys
import tempfile
from pathlib import Path


def run(args):
    return subprocess.run(["python3", "deploy/tk_jsonsample.py", *args],
                          capture_output=True, text=True)


def main():
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        data = root / "data.jsonl"
        with data.open("w", encoding="utf-8") as handle:
            for index in range(100):
                handle.write(f'{{"i": {index}}}\n')
        out = root / "sample.jsonl"
        result = run([str(data), "--out", str(out), "--count", "10", "--seed", "7"])
        assert result.returncode == 0, result.stderr
        first = out.read_bytes()
        assert len(first.splitlines()) == 10
        result = run([str(data), "--out", str(out), "--count", "10", "--seed", "7",
                      "--force"])
        assert result.returncode == 0, result.stderr
        assert out.read_bytes() == first
        result = run([str(data), "--out", str(root / "frac.jsonl"),
                      "--fraction", "0.25", "--seed", "7"])
        assert result.returncode == 0, result.stderr
        rows = (root / "frac.jsonl").read_text(encoding="utf-8").splitlines()
        assert 0 < len(rows) < 100
    print("✓ test_json_sample passed")


if __name__ == "__main__":
    main()
