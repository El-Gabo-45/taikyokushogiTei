#!/usr/bin/env python3
"""deploy/chk_tk_csv2jsonl.py — validate CSV to JSONL import."""
import json
import subprocess
import sys
import tempfile
from pathlib import Path


def run(args):
    return subprocess.run(["python3", "deploy/tk_csv2jsonl.py", *args],
                          capture_output=True, text=True)


def main():
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        source = root / "rows.csv"
        source.write_text(
            "name,score,ply,ok\nA,1.5,3,true\nB,,4,false\n", encoding="utf-8")
        out = root / "rows.jsonl"
        result = run([str(source), "--out", str(out),
                      "--types", "score:float,ply:int,ok:bool"])
        assert result.returncode == 0, result.stderr
        rows = [json.loads(line) for line in out.read_text(encoding="utf-8").splitlines()]
        assert rows[0] == {"name": "A", "score": 1.5, "ply": 3, "ok": True}
        assert rows[1] == {"name": "B", "ply": 4, "ok": False}
        result = run([str(source), "--out", str(out)])
        assert result.returncode != 0  # exists without --force
        result = run([str(source), "--out", str(out), "--force", "--keep-empty"])
        assert result.returncode == 0, result.stderr
        rows = [json.loads(line) for line in out.read_text(encoding="utf-8").splitlines()]
        assert rows[1]["score"] == ""
        result = run([str(source), "--out", str(root / "x.jsonl"),
                      "--force", "--types", "score:nope"])
        assert result.returncode != 0
    print("✓ test_csv_to_jsonl passed")


if __name__ == "__main__":
    main()
