#!/usr/bin/env python3
"""deploy/chk_tk_promote.py — test winner teacher promotion."""
import subprocess
import sys
import tempfile
from pathlib import Path


def main():
    tool = Path(__file__).resolve().with_name("tk_promote.py")
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        winner = root / "winner.tkn"
        winner.write_text("winner\n", encoding="utf-8")
        result = subprocess.run(
            [sys.executable, str(tool), "--winner", str(winner)],
            cwd=root, capture_output=True, text=True,
        )
        if result.returncode != 0:
            print("✗ winner_teacher failed")
            print(result.stderr)
            sys.exit(1)
        assert (root / "models" / "teacher.tkn").exists()
    print("✓ test_winner_teacher passed")


if __name__ == "__main__":
    main()
