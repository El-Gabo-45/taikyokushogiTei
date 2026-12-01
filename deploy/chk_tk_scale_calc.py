#!/usr/bin/env python3
"""deploy/chk_tk_scale_calc.py — test sigmoid-scale computation."""
import subprocess
import sys
import tempfile
from pathlib import Path

TOOL = Path(__file__).resolve().parent / "tk_scale_calc.py"


def run(*args):
    return subprocess.run([sys.executable, str(TOOL), *args],
                          capture_output=True, text=True)


def main():
    with tempfile.TemporaryDirectory() as tmp:
        labels = Path(tmp) / "labels.jsonl"
        labels.write_text('{"score": 1000}\n{"score": -3000}\n', encoding="utf-8")
        result = run(str(labels))
        assert result.returncode == 0, result.stderr
        assert "median |score|: 2000" in result.stdout
        scale = int(result.stdout.rsplit(":", 1)[1].strip())
        assert scale >= 2000, scale

        high = Path(tmp) / "high.jsonl"
        high.write_text('{"score": 1000000}\n', encoding="utf-8")
        result = run(str(high))
        assert result.returncode == 0, result.stderr
        assert result.stdout.endswith("sigmoid scale SC: 200000\n")

        empty = Path(tmp) / "empty.jsonl"
        empty.write_text("\n", encoding="utf-8")
        result = run(str(empty))
        assert result.returncode != 0
        assert "no scores found" in result.stderr

        result = run(str(Path(tmp) / "missing.jsonl"))
        assert result.returncode != 0
    print("✓ test_scale_calc passed")


if __name__ == "__main__":
    main()
