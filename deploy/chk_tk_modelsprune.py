#!/usr/bin/env python3
"""deploy/chk_tk_modelsprune.py — validate model pruning safeguards."""
import json
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path


def main():
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        now = time.time()
        names = ["old1.tkn", "old2.tkn", "new1.tkn", "new2.tkn"]
        for index, name in enumerate(names):
            path = root / name
            path.write_bytes(b"x" * (index + 1))
            os.utime(path, (now - (10 - index) * 86400, now - (10 - index) * 86400))
        champion = root / "champion.tkn"
        champion.write_bytes(b"champ")
        os.utime(champion, (now - 30 * 86400, now - 30 * 86400))

        result = subprocess.run(
            ["python3", "deploy/tk_modelsprune.py", str(root), "--keep", "2",
             "--protect", "*champion*", "--json"],
            capture_output=True, text=True,
        )
        assert result.returncode == 0, result.stderr
        report = json.loads(result.stdout)
        candidates = sorted(Path(item["path"]).name for item in report["candidates"])
        assert candidates == ["old1.tkn", "old2.tkn"], candidates
        assert champion.exists() and len(list(root.iterdir())) == 5

        result = subprocess.run(
            ["python3", "deploy/tk_modelsprune.py", str(root), "--keep", "2",
             "--protect", "*champion*", "--apply"],
            capture_output=True, text=True,
        )
        assert result.returncode == 0, result.stderr
        remaining = sorted(path.name for path in root.iterdir())
        assert remaining == ["champion.tkn", "new1.tkn", "new2.tkn"], remaining
    print("✓ test_models_prune passed")


if __name__ == "__main__":
    main()
