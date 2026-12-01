#!/usr/bin/env python3
"""deploy/chk_tk_jsonsplit.py — validate group-safe deterministic splits."""
import json
import subprocess
import sys
import tempfile
from pathlib import Path


def run(args):
    return subprocess.run(["python3", "deploy/tk_jsonsplit.py", *args],
                          capture_output=True, text=True)


def main():
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        data = root / "data.jsonl"
        with data.open("w", encoding="utf-8") as handle:
            for game in range(20):
                for ply in range(2):
                    handle.write(json.dumps({"game_id": f"g{game}", "ply": ply}) + "\n")
        out = root / "split"
        result = run([str(data), "--out", str(out), "--ratios", "0.5,0.25,0.25"])
        assert result.returncode == 0, result.stderr
        seen = {}
        total = 0
        for name in ("train", "val", "test"):
            rows = [json.loads(line) for line in
                    (out / f"{name}.jsonl").read_text(encoding="utf-8").splitlines()]
            total += len(rows)
            for row in rows:
                previous = seen.get(row["game_id"])
                assert previous is None or previous == name, "game leaked across splits"
                seen[row["game_id"]] = name
        assert total == 40 and len(seen) == 20
        first = {name: (out / f"{name}.jsonl").read_bytes() for name in ("train", "val", "test")}
        result = run([str(data), "--out", str(out), "--ratios", "0.5,0.25,0.25",
                      "--force"])
        assert result.returncode == 0, result.stderr
        for name, payload in first.items():
            assert (out / f"{name}.jsonl").read_bytes() == payload
    print("✓ test_json_split passed")


if __name__ == "__main__":
    main()
