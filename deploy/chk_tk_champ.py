#!/usr/bin/env python3
"""deploy/chk_tk_champ.py — test champion teacher promotion in a sandbox."""
import subprocess
import sys
import tempfile
from pathlib import Path

TOOL = Path(__file__).resolve().parent / "tk_champ.py"


def run(*args, cwd):
    return subprocess.run([sys.executable, str(TOOL), *args],
                          cwd=cwd, capture_output=True, text=True)


def main():
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        first = root / "first.tkn"
        second = root / "second.tkn"
        first.write_text("first\n", encoding="utf-8")
        second.write_text("second\n", encoding="utf-8")

        result = run("--status", cwd=root)
        assert result.returncode == 0, result.stderr
        assert "champion: none" in result.stdout

        result = run("--promote", str(first), cwd=root)
        assert result.returncode == 0, result.stderr
        champion = root / "models" / "champion.tkn"
        assert champion.read_text(encoding="utf-8") == "first\n"

        result = run("--promote", str(second), cwd=root)
        assert result.returncode == 0, result.stderr
        assert champion.read_text(encoding="utf-8") == "second\n"
        assert (root / "models" / "champion_previous.tkn").read_text(encoding="utf-8") == "first\n"

        result = run("--rollback", cwd=root)
        assert result.returncode == 0, result.stderr
        assert champion.read_text(encoding="utf-8") == "first\n"

        result = run("--promote", str(root / "missing.tkn"), cwd=root)
        assert result.returncode != 0
    print("✓ test_champion_teacher passed")


if __name__ == "__main__":
    main()
