#!/usr/bin/env python3
"""deploy/chk_tk_jsonlfields.py — validate JSONL field inventory."""
import json
import subprocess
import sys
import tempfile
from pathlib import Path


def main():
    with tempfile.TemporaryDirectory() as tmp:
        data = Path(tmp) / "fields.jsonl"
        data.write_text(
            '{"id": 1, "score": 10.5, "tag": "a"}\n'
            '{"id": 2, "score": -3, "tag": null}\n',
            encoding="utf-8",
        )
        result = subprocess.run(
            ["python3", "deploy/tk_jsonlfields.py", str(data), "--json"],
            capture_output=True, text=True,
        )
        assert result.returncode == 0, result.stderr
        report = json.loads(result.stdout)
        fields = report[str(data)]["fields"]
        assert report[str(data)]["rows"] == 2
        assert fields["id"]["present"] == 2
        assert fields["score"]["min"] == -3
        assert fields["score"]["max"] == 10.5
        assert fields["tag"]["null"] == 1
    print("✓ test_jsonl_fields passed")


if __name__ == "__main__":
    main()
