#!/usr/bin/env python3
"""deploy/chk_tk_modelindex.py — validate model inventory."""
import json
import subprocess
import sys
import tempfile
from pathlib import Path


def main():
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        (root / "nets").mkdir()
        (root / "nets" / "a.tkn").write_bytes(b"model-a")
        (root / "nets" / "b.nnue").write_bytes(b"model-b")
        (root / "nets" / "notes.txt").write_text("skip", encoding="utf-8")
        out = root / "index.json"
        result = subprocess.run(
            ["python3", "deploy/tk_modelindex.py", str(root),
             "--out", str(out), "--json"],
            capture_output=True, text=True,
        )
        assert result.returncode == 0, result.stderr
        index = json.loads(result.stdout)
        assert index["count"] == 2 and index["bytes"] > 0
        paths = sorted(row["path"] for row in index["models"])
        assert paths[0].endswith("a.tkn") and paths[1].endswith("b.nnue")
        assert json.loads(out.read_text(encoding="utf-8"))["count"] == 2

        result = subprocess.run(
            ["python3", "deploy/tk_modelindex.py", str(root / "none")],
            capture_output=True, text=True,
        )
        assert result.returncode != 0
    print("✓ test_model_index passed")


if __name__ == "__main__":
    main()
