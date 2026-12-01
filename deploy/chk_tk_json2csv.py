#!/usr/bin/env python3
"""deploy/chk_tk_json2csv.py — validate JSONL to CSV export."""
import csv
import subprocess
import sys
import tempfile
from pathlib import Path


def run(args):
    return subprocess.run(["python3", "deploy/tk_json2csv.py", *args],
                          capture_output=True, text=True)


def main():
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        data = root / "rows.jsonl"
        data.write_text(
            '{"id": 1, "tags": ["a"], "nested": {"x": 2}}\n'
            '{"id": 2, "extra": true}\n',
            encoding="utf-8",
        )
        out = root / "rows.csv"
        result = run([str(data), "--out", str(out)])
        assert result.returncode == 0, result.stderr
        rows = list(csv.reader(out.open(encoding="utf-8")))
        assert rows[0] == ["id", "tags", "nested", "extra"]
        assert rows[1][0] == "1" and rows[1][1] == '["a"]'

        flat = root / "flat.csv"
        result = run([str(data), "--out", str(flat), "--flatten"])
        assert result.returncode == 0, result.stderr
        flat_rows = list(csv.reader(flat.open(encoding="utf-8")))
        assert "nested.x" in flat_rows[0]
        bare = root / "bare.csv"
        result = run([str(data), "--out", str(bare), "--flatten", "--no-header"])
        assert result.returncode == 0, result.stderr
        assert len(list(csv.reader(bare.open(encoding="utf-8")))) == 2

        result = run([str(data), "--out", str(out), "--columns", "nope"])
        assert result.returncode != 0
    print("✓ test_json_to_csv passed")


if __name__ == "__main__":
    main()
