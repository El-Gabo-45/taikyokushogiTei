#!/usr/bin/env python3
"""deploy/chk_tk_tourneysummary.py — validate tournament standings."""
import json
import subprocess
import sys
import tempfile
from pathlib import Path


def main():
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        results = root / "results.jsonl"
        results.write_text(
            '{"white": "A", "black": "B", "result": "1-0"}\n'
            '{"white": "B", "black": "A", "result": "1/2-1/2"}\n'
            '{"white": "A", "black": "B", "winner": "black"}\n'
            '{"white": "C", "black": "A", "score": 0.0}\n'
            '{"bogus": true}\n',
            encoding="utf-8",
        )
        result = subprocess.run(
            ["python3", "deploy/tk_tourneysummary.py", str(results), "--json"],
            capture_output=True, text=True,
        )
        assert result.returncode == 0, result.stderr
        report = json.loads(result.stdout)
        assert report["games"] == 4 and report["draws"] == 1 and report["skipped"] == 1
        rows = {row["player"]: row for row in report["standings"]}
        assert rows["A"]["games"] == 4 and rows["A"]["score"] == 2.5
        assert rows["B"]["games"] == 3 and rows["B"]["score"] == 1.5
        assert rows["C"]["wins"] == 0 and rows["C"]["losses"] == 1

        single = root / "single.json"
        single.write_text(json.dumps([
            {"player": "X", "opponent": "Y", "score": 1.0},
            {"player": "Y", "opponent": "X", "score": 1.0},
        ]), encoding="utf-8")
        result = subprocess.run(
            ["python3", "deploy/tk_tourneysummary.py", str(single), "--json"],
            capture_output=True, text=True,
        )
        assert result.returncode == 0, result.stderr
        report = json.loads(result.stdout)
        assert report["games"] == 2
        assert {row["player"] for row in report["standings"]} == {"X", "Y"}
    print("✓ test_tourney_summary passed")


if __name__ == "__main__":
    main()
